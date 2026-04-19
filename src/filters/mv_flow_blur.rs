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
    util::{PixelInt, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut},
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

fn make_vector_small_masks(
    fake_gop: &FakeGroupOfPlanes,
    blk_x: usize,
    blk_y: usize,
) -> (Vec<i16>, Vec<i16>) {
    let mut vx = vec![0; blk_x * blk_y];
    let mut vy = vec![0; blk_x * blk_y];

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            *get_dbg_mut(&mut vx, bx + by * blk_x) = block.vector.x as i16;
            *get_dbg_mut(&mut vy, bx + by * blk_x) = block.vector.y as i16;
        }
    }

    (vx, vy)
}

fn vector_small_mask_y_to_uv(v_small_y: &[i16], ratio_uv: usize) -> Vec<i16> {
    v_small_y
        .iter()
        .map(|value| if ratio_uv == 2 { *value >> 1 } else { *value })
        .collect()
}

fn flow_blur_plane<T: PixelInt>(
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

fn read_flow_blur_super_props<'core>(
    super_clip: &Node<'core>,
) -> Result<(NonZeroUsize, usize, Subpel)> {
    let evil = super_clip.get_frame(0).map_err(|err| {
        anyhow!("FlowBlur: failed to retrieve first frame from super clip. Error message: {err}")
    })?;

    let props = evil.props();
    let missing = "FlowBlur: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?";
    let invalid = "FlowBlur: parameters from super clip appear to be wrong.";

    let super_height = NonZeroUsize::new(
        usize::try_from(
            props
                .get_int("Super_height")
                .map_err(|_| anyhow!(missing))?,
        )
        .map_err(|_| anyhow!(invalid))?,
    )
    .ok_or_else(|| anyhow!(invalid))?;

    let super_hpad = usize::try_from(props.get_int("Super_hpad").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;

    let super_pel = Subpel::try_from(props.get_int("Super_pel").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;

    Ok((super_height, super_hpad, super_pel))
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

        let (super_height, super_hpad, super_pel) = read_flow_blur_super_props(&super_clip)?;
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
    fn get_frame_internal<T: PixelInt>(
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
        );
        let (vx_small_y_f, vy_small_y_f) = make_vector_small_masks(
            &fgop_f,
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let mut vx_full_y_b = vec![0i16; self.v_pitch_y.get() * self.mvbw_data.height.get()];
        let mut vy_full_y_b = vec![0i16; self.v_pitch_y.get() * self.mvbw_data.height.get()];
        let mut vx_full_y_f = vec![0i16; self.v_pitch_y.get() * self.mvbw_data.height.get()];
        let mut vy_full_y_f = vec![0i16; self.v_pitch_y.get() * self.mvbw_data.height.get()];

        self.upsizer.resize_i16(
            &mut vx_full_y_b,
            self.v_pitch_y,
            &vx_small_y_b,
            self.mvbw_data.blk_x,
            true,
        );
        self.upsizer.resize_i16(
            &mut vy_full_y_b,
            self.v_pitch_y,
            &vy_small_y_b,
            self.mvbw_data.blk_x,
            false,
        );
        self.upsizer.resize_i16(
            &mut vx_full_y_f,
            self.v_pitch_y,
            &vx_small_y_f,
            self.mvfw_data.blk_x,
            true,
        );
        self.upsizer.resize_i16(
            &mut vy_full_y_f,
            self.v_pitch_y,
            &vy_small_y_f,
            self.mvfw_data.blk_x,
            false,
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
                &vx_full_y_b,
                &vx_full_y_f,
                &vy_full_y_b,
                &vy_full_y_f,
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

            let mut vx_full_uv_b = vec![0i16; self.v_pitch_uv.get() * self.height_uv.get()];
            let mut vy_full_uv_b = vec![0i16; self.v_pitch_uv.get() * self.height_uv.get()];
            let mut vx_full_uv_f = vec![0i16; self.v_pitch_uv.get() * self.height_uv.get()];
            let mut vy_full_uv_f = vec![0i16; self.v_pitch_uv.get() * self.height_uv.get()];

            upsizer_uv.resize_i16(
                &mut vx_full_uv_b,
                self.v_pitch_uv,
                &vx_small_uv_b,
                self.mvbw_data.blk_x,
                true,
            );
            upsizer_uv.resize_i16(
                &mut vy_full_uv_b,
                self.v_pitch_uv,
                &vy_small_uv_b,
                self.mvbw_data.blk_x,
                false,
            );
            upsizer_uv.resize_i16(
                &mut vx_full_uv_f,
                self.v_pitch_uv,
                &vx_small_uv_f,
                self.mvfw_data.blk_x,
                true,
            );
            upsizer_uv.resize_i16(
                &mut vy_full_uv_f,
                self.v_pitch_uv,
                &vy_small_uv_f,
                self.mvfw_data.blk_x,
                false,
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
                    &vx_full_uv_b,
                    &vx_full_uv_f,
                    &vy_full_uv_b,
                    &vy_full_uv_f,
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
