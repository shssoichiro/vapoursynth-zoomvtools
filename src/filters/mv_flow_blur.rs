#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use anyhow::{Result, anyhow, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    map::OwnedMap,
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};

use crate::{
    PLUGIN_IDENTIFIER,
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, Subpel},
    resize::SimpleResize,
    util::{Pixel, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut},
};

use super::mv_flow_shared::{
    make_vector_small_masks, read_flow_super_props, resize_vector_pair, vector_small_mask_y_to_uv,
};

pub struct FlowBlur<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    blur256: i32,
    prec: i32,
    thscd1: u64,
    thscd2: u64,
    width_uv: NonZeroUsize,
    height_uv: NonZeroUsize,
    h_padding_uv: usize,
    v_padding_uv: usize,
    v_pitch_y: NonZeroUsize,
    v_pitch_uv: NonZeroUsize,
    upsizer: SimpleResize,
    upsizer_uv: Option<SimpleResize>,
}

fn flow_blur_plane<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    reference: &[T],
    ref_stride: usize,
    ref_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    vector_pitch: usize,
    width: usize,
    height: usize,
    blur256: i32,
    prec: i32,
    pel: Subpel,
) {
    let pel_log = pel.log();

    for y in 0..height {
        for x in 0..width {
            let ref_index = ref_origin_offset
                + ((y * ref_stride) << pel_log) as isize
                + (x << pel_log) as isize;
            let center_index =
                usize::try_from(ref_index).expect("flow blur reference index must be in range");
            let mut blurred_sum: u64 =
                <T as num_traits::AsPrimitive<u64>>::as_(*get_dbg(reference, center_index));

            let vx_f0 = *get_dbg(vx_full_f, y * vector_pitch + x) as i32 * blur256;
            let vy_f0 = *get_dbg(vy_full_f, y * vector_pitch + x) as i32 * blur256;
            let m_f = (vx_f0.abs().max(vy_f0.abs()) / prec) >> 8;
            if m_f > 0 {
                let step_x = vx_f0 / m_f;
                let step_y = vy_f0 / m_f;
                let mut vx = step_x;
                let mut vy = step_y;
                for _ in 0..m_f {
                    let sample_index =
                        ref_index + (vy >> 8) as isize * ref_stride as isize + (vx >> 8) as isize;
                    let sample_index = usize::try_from(sample_index)
                        .expect("flow blur forward sample index must be in range");
                    blurred_sum +=
                        <T as num_traits::AsPrimitive<u64>>::as_(*get_dbg(reference, sample_index));
                    vx += step_x;
                    vy += step_y;
                }
            }

            let vx_b0 = *get_dbg(vx_full_b, y * vector_pitch + x) as i32 * blur256;
            let vy_b0 = *get_dbg(vy_full_b, y * vector_pitch + x) as i32 * blur256;
            let m_b = (vx_b0.abs().max(vy_b0.abs()) / prec) >> 8;
            if m_b > 0 {
                let step_x = vx_b0 / m_b;
                let step_y = vy_b0 / m_b;
                let mut vx = step_x;
                let mut vy = step_y;
                for _ in 0..m_b {
                    let sample_index =
                        ref_index + (vy >> 8) as isize * ref_stride as isize + (vx >> 8) as isize;
                    let sample_index = usize::try_from(sample_index)
                        .expect("flow blur backward sample index must be in range");
                    blurred_sum +=
                        <T as num_traits::AsPrimitive<u64>>::as_(*get_dbg(reference, sample_index));
                    vx += step_x;
                    vy += step_y;
                }
            }

            let denominator = (m_f + m_b + 1) as u64;
            *get_dbg_mut(dst, y * dst_stride + x) =
                T::from_u32_or_max_value((blurred_sum / denominator) as u32);
        }
    }
}

impl<'core> FlowBlur<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        blur: Option<f64>,
        prec: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let blur = blur.unwrap_or(50.0);
        let prec = prec.unwrap_or(1);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0.0..=200.0).contains(&blur),
            "FlowBlur: blur must be between 0 and 200 % (inclusive)."
        );
        ensure!(prec >= 1, "FlowBlur: prec must be at least 1.");
        // RATIONALE: C forwards `opt` into `simpleInit`, but current Rust `SimpleResize`
        // chooses implementation internally and has no exposed optimization switch.

        let (super_height, super_hpad, super_pel) = read_flow_super_props(&super_clip, "FlowBlur")?;
        let mvbw_data = MVAnalysisData::from_vector_clip(&mvbw, "FlowBlur", "mvbw")?;
        let mvfw_data = MVAnalysisData::from_vector_clip(&mvfw, "FlowBlur", "mvfw")?;

        mvbw_data.scale_thscd(&mut thscd1, &mut thscd2, "FlowBlur")?;
        mvbw_data.check_similarity(&mvfw_data, "FlowBlur", "mvbw", "mvfw")?;

        ensure!(
            mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
            "FlowBlur: cannot use motion vectors with absolute frame references."
        );
        ensure!(
            mvbw_data.delta_frame == mvfw_data.delta_frame,
            "FlowBlur: mvbw and mvfw must be generated with the same delta."
        );
        ensure!(
            mvbw_data.is_backward,
            "FlowBlur: mvbw must be generated with isb=True."
        );
        ensure!(
            !mvfw_data.is_backward,
            "FlowBlur: mvfw must be generated with isb=False."
        );

        let info = clip.info();
        let format = info.format;

        if matches!(info.resolution, Property::Variable)
            || format.bits_per_sample() > 16
            || format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!(
                "FlowBlur: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            );
        }

        let super_width = match super_clip.info().resolution {
            Property::Variable => bail!("super clip from mv.Super must be constant"),
            Property::Constant(resolution) => resolution.width,
        };

        let vectors_super_width = super_hpad
            .checked_mul(2)
            .and_then(|padding| super_width.checked_sub(padding))
            .ok_or_else(|| anyhow!("FlowBlur: wrong source or super clip frame size."))?;

        ensure!(
            mvbw_data.height == super_height
                && mvbw_data.width.get() == vectors_super_width
                && mvbw_data.pel == super_pel,
            "FlowBlur: wrong source or super clip frame size."
        );

        let finest = if mvbw_data.pel == Subpel::Full {
            super_clip
        } else {
            let plugin = core
                .get_plugin_by_id(PLUGIN_IDENTIFIER)?
                .expect("our own plugin should exist");
            let mut args = OwnedMap::new(api);
            args.set_node("super_clip", &super_clip)?;
            plugin.invoke("Finest", &args)?.get_video_node("clip")?
        };

        let x_ratio_uv = NonZeroUsize::from(mvbw_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(mvbw_data.y_ratio_uv);

        let width_uv = NonZeroUsize::new(mvbw_data.width.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowBlur: wrong source or super clip frame size."))?;
        let height_uv = NonZeroUsize::new(mvbw_data.height.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowBlur: wrong source or super clip frame size."))?;

        let upsizer = SimpleResize::new(
            mvbw_data.width,
            mvbw_data.height,
            mvbw_data.blk_x,
            mvbw_data.blk_y,
            mvbw_data.width,
            mvbw_data.height,
            mvbw_data.pel,
        );

        let upsizer_uv = if format.color_family() == ColorFamily::Gray {
            None
        } else {
            Some(SimpleResize::new(
                width_uv,
                height_uv,
                mvbw_data.blk_x,
                mvbw_data.blk_y,
                width_uv,
                height_uv,
                mvbw_data.pel,
            ))
        };

        Ok(Self {
            node: clip,
            info,
            finest,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            blur256: (blur * 256.0 / 200.0) as i32,
            prec: prec as i32,
            thscd1,
            thscd2,
            width_uv,
            height_uv,
            h_padding_uv: mvbw_data.h_padding / x_ratio_uv.get(),
            v_padding_uv: mvbw_data.v_padding / y_ratio_uv.get(),
            v_pitch_y: mvbw_data.width,
            v_pitch_uv: width_uv,
            upsizer,
            upsizer_uv,
        })
    }

    #[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = self.mvbw_data.delta_frame;
        if !(n as isize - off >= 0 && n as isize + off < self.info.num_frames as isize) {
            return Ok(self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let mvfw = self
            .mvfw
            .get_frame_filter(context, n + off as usize)
            .expect("frame is present");
        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        fgop_f.update(mvfw.props().get_data(PROP_VECTORS)?)?;
        let is_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvfw);

        let mvbw = self
            .mvbw
            .get_frame_filter(context, n - off as usize)
            .expect("frame is present");
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);
        fgop_b.update(mvbw.props().get_data(PROP_VECTORS)?)?;
        let is_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvbw);

        if !(is_usable_b && is_usable_f) {
            return Ok(self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let ref_ = self
            .finest
            .get_frame_filter(context, n)
            .expect("frame is present");
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowBlur: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&ref_), self.info.format, resolution)
        };

        let (vx_small_y_b, vy_small_y_b) = make_vector_small_masks(
            &fgop_b,
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
        );
        let (vx_small_y_f, vy_small_y_f) = make_vector_small_masks(
            &fgop_f,
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let vectors_y_b = resize_vector_pair(
            &self.upsizer,
            self.mvbw_data.blk_x,
            self.v_pitch_y,
            self.mvbw_data.height,
            &vx_small_y_b,
            &vy_small_y_b,
        );
        let vectors_y_f = resize_vector_pair(
            &self.upsizer,
            self.mvfw_data.blk_x,
            self.v_pitch_y,
            self.mvfw_data.height,
            &vx_small_y_f,
            &vy_small_y_f,
        );

        {
            let ref_stride = ref_.stride(0) / size_of::<T>();
            let dst_stride = dst.stride(0) / size_of::<T>();
            let ref_origin_offset =
                (ref_stride * self.mvbw_data.v_padding * self.mvbw_data.pel as usize
                    + self.mvbw_data.h_padding * self.mvbw_data.pel as usize)
                    as isize;
            let dst_plane = plane_with_padding_mut::<T>(&mut dst, 0)?;
            let ref_plane = plane_with_padding::<T>(&ref_, 0)?;

            flow_blur_plane(
                dst_plane,
                dst_stride,
                ref_plane,
                ref_stride,
                ref_origin_offset,
                &vectors_y_b.vx_full,
                &vectors_y_f.vx_full,
                &vectors_y_b.vy_full,
                &vectors_y_f.vy_full,
                self.v_pitch_y.get(),
                self.mvbw_data.width.get(),
                self.mvbw_data.height.get(),
                self.blur256,
                self.prec,
                self.mvbw_data.pel,
            );
        }

        if let Some(upsizer_uv) = &self.upsizer_uv {
            let vx_small_uv_b =
                vector_small_mask_y_to_uv(&vx_small_y_b, self.mvbw_data.x_ratio_uv.get() as usize);
            let vy_small_uv_b =
                vector_small_mask_y_to_uv(&vy_small_y_b, self.mvbw_data.y_ratio_uv.get() as usize);
            let vx_small_uv_f =
                vector_small_mask_y_to_uv(&vx_small_y_f, self.mvfw_data.x_ratio_uv.get() as usize);
            let vy_small_uv_f =
                vector_small_mask_y_to_uv(&vy_small_y_f, self.mvfw_data.y_ratio_uv.get() as usize);

            let vectors_uv_b = resize_vector_pair(
                upsizer_uv,
                self.mvbw_data.blk_x,
                self.v_pitch_uv,
                self.height_uv,
                &vx_small_uv_b,
                &vy_small_uv_b,
            );
            let vectors_uv_f = resize_vector_pair(
                upsizer_uv,
                self.mvfw_data.blk_x,
                self.v_pitch_uv,
                self.height_uv,
                &vx_small_uv_f,
                &vy_small_uv_f,
            );

            for plane in [1_usize, 2] {
                let ref_stride = ref_.stride(plane) / size_of::<T>();
                let dst_stride = dst.stride(plane) / size_of::<T>();
                let ref_origin_offset =
                    (ref_stride * self.v_padding_uv * self.mvbw_data.pel as usize
                        + self.h_padding_uv * self.mvbw_data.pel as usize)
                        as isize;
                let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
                let ref_plane = plane_with_padding::<T>(&ref_, plane)?;

                flow_blur_plane(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    ref_origin_offset,
                    &vectors_uv_b.vx_full,
                    &vectors_uv_f.vx_full,
                    &vectors_uv_b.vy_full,
                    &vectors_uv_f.vy_full,
                    self.v_pitch_uv.get(),
                    self.width_uv.get(),
                    self.height_uv.get(),
                    self.blur256,
                    self.prec,
                    self.mvbw_data.pel,
                );
            }
        }

        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for FlowBlur<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        let info = self.info;
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        // integer offset of reference frame
        let off = self.mvbw_data.delta_frame;

        if n as isize - off >= 0 && n as isize + off < self.info.num_frames as isize {
            self.mvbw.request_frame_filter(context, n - off as usize);
            self.mvfw.request_frame_filter(context, n + off as usize);
        }

        self.finest.request_frame_filter(context, n);
        self.node.request_frame_filter(context, n);

        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("FlowBlur: does not support clips greater than 16 bits"),
        })
    }
}
