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
    util::{
        Pixel, blend_plane, check_and_pad_mask_small, make_vector_occlusion_mask_time,
        plane_with_padding, plane_with_padding_mut,
    },
};

use super::{
    mv_flow_interpolation::{flow_inter, flow_inter_extra, resize_interpolation_field},
    mv_flow_shared::{
        check_and_pad_small_vectors, make_vector_small_masks, read_flow_super_props,
        resize_vector_pair, vector_small_mask_y_to_uv,
    },
};

pub struct FlowInter<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    time256: i32,
    ml: f64,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    blk_x_padded: NonZeroUsize,
    blk_y_padded: NonZeroUsize,
    height_padded: NonZeroUsize,
    height_padded_uv: NonZeroUsize,
    width_uv: NonZeroUsize,
    height_uv: NonZeroUsize,
    h_padding_uv: usize,
    v_padding_uv: usize,
    v_pitch_y: NonZeroUsize,
    v_pitch_uv: NonZeroUsize,
    upsizer: SimpleResize,
    upsizer_uv: Option<SimpleResize>,
}

impl<'core> FlowInter<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        time: Option<f64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let time = time.unwrap_or(50.0);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0.0..=100.0).contains(&time),
            "FlowInter: time must be between 0 and 100 % (inclusive)."
        );
        ensure!(ml > 0.0, "FlowInter: ml must be greater than 0.");

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "FlowInter")?;
        let mvbw_data = MVAnalysisData::from_vector_clip(&mvbw, "FlowInter", "mvbw")?;
        let mvfw_data = MVAnalysisData::from_vector_clip(&mvfw, "FlowInter", "mvfw")?;

        mvbw_data.scale_thscd(&mut thscd1, &mut thscd2, "FlowInter")?;
        mvbw_data.check_similarity(&mvfw_data, "FlowInter", "mvbw", "mvfw")?;

        ensure!(
            mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
            "FlowInter: cannot use motion vectors with absolute frame references."
        );
        ensure!(
            mvbw_data.delta_frame == mvfw_data.delta_frame,
            "FlowInter: mvbw and mvfw must be generated with the same delta."
        );
        ensure!(
            mvbw_data.is_backward,
            "FlowInter: mvbw must be generated with isb=True."
        );
        ensure!(
            !mvfw_data.is_backward,
            "FlowInter: mvfw must be generated with isb=False."
        );

        let finest = if mvbw_data.pel == Subpel::Full {
            super_clip.clone()
        } else {
            let plugin = core
                .get_plugin_by_id(PLUGIN_IDENTIFIER)?
                .expect("our own plugin should exist");
            let mut args = OwnedMap::new(api);
            args.set_node("super_clip", super_clip)?;
            plugin.invoke("Finest", &args)?.get_video_node("clip")?
        };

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
                "FlowInter: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            );
        }

        let super_width = match super_clip.info().resolution {
            Property::Variable => bail!("super clip from mv.Super must be constant"),
            Property::Constant(resolution) => resolution.width,
        };

        let vectors_super_width = super_hpad
            .checked_mul(2)
            .and_then(|padding| super_width.checked_sub(padding))
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;

        ensure!(
            mvbw_data.height == super_height
                && mvbw_data.width.get() == vectors_super_width
                && mvbw_data.pel == super_pel,
            "FlowInter: wrong source or super clip frame size."
        );

        let mut blk_x_padded = mvbw_data.blk_x.get();
        while blk_x_padded * (mvbw_data.blk_size_x.get() - mvbw_data.overlap_x)
            + mvbw_data.overlap_x
            < mvbw_data.width.get()
        {
            blk_x_padded += 1;
        }

        let mut blk_y_padded = mvbw_data.blk_y.get();
        while blk_y_padded * (mvbw_data.blk_size_y.get() - mvbw_data.overlap_y)
            + mvbw_data.overlap_y
            < mvbw_data.height.get()
        {
            blk_y_padded += 1;
        }

        let blk_x_padded = NonZeroUsize::new(blk_x_padded)
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let blk_y_padded = NonZeroUsize::new(blk_y_padded)
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;

        let width_padded = NonZeroUsize::new(
            blk_x_padded.get() * (mvbw_data.blk_size_x.get() - mvbw_data.overlap_x)
                + mvbw_data.overlap_x,
        )
        .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let height_padded = NonZeroUsize::new(
            blk_y_padded.get() * (mvbw_data.blk_size_y.get() - mvbw_data.overlap_y)
                + mvbw_data.overlap_y,
        )
        .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;

        let x_ratio_uv = NonZeroUsize::from(mvbw_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(mvbw_data.y_ratio_uv);

        let width_padded_uv = NonZeroUsize::new(width_padded.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let height_padded_uv = NonZeroUsize::new(height_padded.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let width_uv = NonZeroUsize::new(mvbw_data.width.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let height_uv = NonZeroUsize::new(mvbw_data.height.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;

        let v_pitch_y = NonZeroUsize::new((width_padded.get() + 15) & !15)
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;
        let v_pitch_uv = NonZeroUsize::new((width_padded_uv.get() + 15) & !15)
            .ok_or_else(|| anyhow!("FlowInter: wrong source or super clip frame size."))?;

        let upsizer = SimpleResize::new(
            width_padded,
            height_padded,
            blk_x_padded,
            blk_y_padded,
            mvbw_data.width,
            mvbw_data.height,
            mvbw_data.pel,
        );

        let upsizer_uv = if format.color_family() == ColorFamily::Gray {
            None
        } else {
            Some(SimpleResize::new(
                width_padded_uv,
                height_padded_uv,
                blk_x_padded,
                blk_y_padded,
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
            time256: (time * 256.0 / 100.0) as i32,
            ml,
            blend,
            thscd1,
            thscd2,
            blk_x_padded,
            blk_y_padded,
            height_padded,
            height_padded_uv,
            width_uv,
            height_uv,
            h_padding_uv: mvbw_data.h_padding / x_ratio_uv.get(),
            v_padding_uv: mvbw_data.v_padding / y_ratio_uv.get(),
            v_pitch_y,
            v_pitch_uv,
            upsizer,
            upsizer_uv,
        })
    }

    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = self.mvbw_data.delta_frame;
        let future = n + off as usize;

        if future >= self.info.num_frames {
            let src = self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present");
            if self.blend {
                let ref_ = self
                    .node
                    .get_frame_filter(context, self.info.num_frames - 1)
                    .expect("frame is present");
                return self.blended_fallback::<T>(core, &src, &ref_);
            }
            return Ok(src);
        }

        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);

        let mvf = self
            .mvfw
            .get_frame_filter(context, future)
            .expect("frame is present");
        fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
        let is_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvf);

        let mvb = self
            .mvbw
            .get_frame_filter(context, n)
            .expect("frame is present");
        fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
        let is_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvb);

        if !(is_usable_b && is_usable_f) {
            let src = self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present");
            if !self.blend {
                return Ok(src);
            }

            let ref_ = self
                .node
                .get_frame_filter(context, future.min(self.info.num_frames - 1))
                .expect("frame is present");
            return self.blended_fallback::<T>(core, &src, &ref_);
        }

        let src = self
            .finest
            .get_frame_filter(context, n)
            .expect("frame is present");
        let ref_ = self
            .finest
            .get_frame_filter(context, future)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowInter: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let (mut vx_small_y_b, mut vy_small_y_b) = make_vector_small_masks(
            &fgop_b,
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
        );
        let (mut vx_small_y_f, mut vy_small_y_f) = make_vector_small_masks(
            &fgop_f,
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
        );

        check_and_pad_small_vectors(
            &mut vx_small_y_b,
            &mut vy_small_y_b,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
        );
        check_and_pad_small_vectors(
            &mut vx_small_y_f,
            &mut vy_small_y_f,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let mut mask_small_b = make_vector_occlusion_mask_time(
            &fgop_b,
            true,
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
            self.ml,
            1.0,
            self.mvbw_data.pel,
            self.blk_x_padded.get(),
            256 - self.time256,
            self.mvbw_data.blk_size_x.get() - self.mvbw_data.overlap_x,
            self.mvbw_data.blk_size_y.get() - self.mvbw_data.overlap_y,
        );
        let mut mask_small_f = make_vector_occlusion_mask_time(
            &fgop_f,
            false,
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
            self.ml,
            1.0,
            self.mvfw_data.pel,
            self.blk_x_padded.get(),
            self.time256,
            self.mvfw_data.blk_size_x.get() - self.mvfw_data.overlap_x,
            self.mvfw_data.blk_size_y.get() - self.mvfw_data.overlap_y,
        );

        check_and_pad_mask_small(
            &mut mask_small_b,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
        );
        check_and_pad_mask_small(
            &mut mask_small_f,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let field_b = resize_interpolation_field(
            &self.upsizer,
            self.blk_x_padded,
            self.v_pitch_y,
            self.height_padded,
            &vx_small_y_b,
            &vy_small_y_b,
            &mask_small_b,
        );
        let field_f = resize_interpolation_field(
            &self.upsizer,
            self.blk_x_padded,
            self.v_pitch_y,
            self.height_padded,
            &vx_small_y_f,
            &vy_small_y_f,
            &mask_small_f,
        );

        let mvff = self
            .mvfw
            .get_frame_filter(context, n)
            .expect("frame is present");
        fgop_f.update(mvff.props().get_data(PROP_VECTORS)?)?;
        let extra_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvff);

        let mvbb = self
            .mvbw
            .get_frame_filter(context, future)
            .expect("frame is present");
        fgop_b.update(mvbb.props().get_data(PROP_VECTORS)?)?;
        let extra_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvbb);

        #[allow(clippy::type_complexity)]
        let mut extra_small_y: Option<(Vec<i16>, Vec<i16>, Vec<i16>, Vec<i16>)> = None;

        {
            let ref_stride = ref_.stride(0) / size_of::<T>();
            let src_stride = src.stride(0) / size_of::<T>();
            let dst_stride = dst.stride(0) / size_of::<T>();
            let backward_origin_offset =
                (ref_stride * self.mvbw_data.v_padding * self.mvbw_data.pel as usize
                    + self.mvbw_data.h_padding * self.mvbw_data.pel as usize)
                    as isize;
            let forward_origin_offset =
                (src_stride * self.mvbw_data.v_padding * self.mvbw_data.pel as usize
                    + self.mvbw_data.h_padding * self.mvbw_data.pel as usize)
                    as isize;

            let dst_plane = plane_with_padding_mut::<T>(&mut dst, 0)?;
            let ref_plane = plane_with_padding::<T>(&ref_, 0)?;
            let src_plane = plane_with_padding::<T>(&src, 0)?;

            if extra_usable_f && extra_usable_b {
                let (mut vx_small_y_bb, mut vy_small_y_bb) = make_vector_small_masks(
                    &fgop_b,
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                );
                let (mut vx_small_y_ff, mut vy_small_y_ff) = make_vector_small_masks(
                    &fgop_f,
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                );

                check_and_pad_small_vectors(
                    &mut vx_small_y_bb,
                    &mut vy_small_y_bb,
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                );
                check_and_pad_small_vectors(
                    &mut vx_small_y_ff,
                    &mut vy_small_y_ff,
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                );

                let vectors_bb = resize_vector_pair(
                    &self.upsizer,
                    self.blk_x_padded,
                    self.v_pitch_y,
                    self.height_padded,
                    &vx_small_y_bb,
                    &vy_small_y_bb,
                );
                let vectors_ff = resize_vector_pair(
                    &self.upsizer,
                    self.blk_x_padded,
                    self.v_pitch_y,
                    self.height_padded,
                    &vx_small_y_ff,
                    &vy_small_y_ff,
                );

                flow_inter_extra(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    backward_origin_offset,
                    src_plane,
                    src_stride,
                    forward_origin_offset,
                    &field_b.vectors.vx_full,
                    &field_f.vectors.vx_full,
                    &field_b.vectors.vy_full,
                    &field_f.vectors.vy_full,
                    &field_b.mask_full,
                    &field_f.mask_full,
                    self.v_pitch_y.get(),
                    self.mvbw_data.width.get(),
                    self.mvbw_data.height.get(),
                    self.time256,
                    self.mvbw_data.pel,
                    &vectors_bb.vx_full,
                    &vectors_ff.vx_full,
                    &vectors_bb.vy_full,
                    &vectors_ff.vy_full,
                );

                extra_small_y = Some((vx_small_y_bb, vy_small_y_bb, vx_small_y_ff, vy_small_y_ff));
            } else {
                flow_inter(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    backward_origin_offset,
                    src_plane,
                    src_stride,
                    forward_origin_offset,
                    &field_b.vectors.vx_full,
                    &field_f.vectors.vx_full,
                    &field_b.vectors.vy_full,
                    &field_f.vectors.vy_full,
                    &field_b.mask_full,
                    &field_f.mask_full,
                    self.v_pitch_y.get(),
                    self.mvbw_data.width.get(),
                    self.mvbw_data.height.get(),
                    self.time256,
                    self.mvbw_data.pel,
                );
            }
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

            let field_uv_b = resize_interpolation_field(
                upsizer_uv,
                self.blk_x_padded,
                self.v_pitch_uv,
                self.height_padded_uv,
                &vx_small_uv_b,
                &vy_small_uv_b,
                &mask_small_b,
            );
            let field_uv_f = resize_interpolation_field(
                upsizer_uv,
                self.blk_x_padded,
                self.v_pitch_uv,
                self.height_padded_uv,
                &vx_small_uv_f,
                &vy_small_uv_f,
                &mask_small_f,
            );

            let extra_vectors_uv = (extra_usable_f && extra_usable_b).then(|| {
                let (vx_small_y_bb, vy_small_y_bb, vx_small_y_ff, vy_small_y_ff) = extra_small_y
                    .as_ref()
                    .expect("extra vectors exist when both extra clips are usable");
                let vx_small_uv_bb = vector_small_mask_y_to_uv(
                    vx_small_y_bb,
                    self.mvbw_data.x_ratio_uv.get() as usize,
                );
                let vy_small_uv_bb = vector_small_mask_y_to_uv(
                    vy_small_y_bb,
                    self.mvbw_data.y_ratio_uv.get() as usize,
                );
                let vx_small_uv_ff = vector_small_mask_y_to_uv(
                    vx_small_y_ff,
                    self.mvfw_data.x_ratio_uv.get() as usize,
                );
                let vy_small_uv_ff = vector_small_mask_y_to_uv(
                    vy_small_y_ff,
                    self.mvfw_data.y_ratio_uv.get() as usize,
                );

                let vectors_bb = resize_vector_pair(
                    upsizer_uv,
                    self.blk_x_padded,
                    self.v_pitch_uv,
                    self.height_padded_uv,
                    &vx_small_uv_bb,
                    &vy_small_uv_bb,
                );
                let vectors_ff = resize_vector_pair(
                    upsizer_uv,
                    self.blk_x_padded,
                    self.v_pitch_uv,
                    self.height_padded_uv,
                    &vx_small_uv_ff,
                    &vy_small_uv_ff,
                );
                (vectors_bb, vectors_ff)
            });

            for plane in [1_usize, 2] {
                let ref_stride = ref_.stride(plane) / size_of::<T>();
                let src_stride = src.stride(plane) / size_of::<T>();
                let dst_stride = dst.stride(plane) / size_of::<T>();
                let backward_origin_offset =
                    (ref_stride * self.v_padding_uv * self.mvbw_data.pel as usize
                        + self.h_padding_uv * self.mvbw_data.pel as usize)
                        as isize;
                let forward_origin_offset =
                    (src_stride * self.v_padding_uv * self.mvbw_data.pel as usize
                        + self.h_padding_uv * self.mvbw_data.pel as usize)
                        as isize;
                let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
                let ref_plane = plane_with_padding::<T>(&ref_, plane)?;
                let src_plane = plane_with_padding::<T>(&src, plane)?;

                if let Some((vectors_bb, vectors_ff)) = &extra_vectors_uv {
                    flow_inter_extra(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_uv_b.vectors.vx_full,
                        &field_uv_f.vectors.vx_full,
                        &field_uv_b.vectors.vy_full,
                        &field_uv_f.vectors.vy_full,
                        &field_uv_b.mask_full,
                        &field_uv_f.mask_full,
                        self.v_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        self.time256,
                        self.mvbw_data.pel,
                        &vectors_bb.vx_full,
                        &vectors_ff.vx_full,
                        &vectors_bb.vy_full,
                        &vectors_ff.vy_full,
                    );
                } else {
                    flow_inter(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_uv_b.vectors.vx_full,
                        &field_uv_f.vectors.vx_full,
                        &field_uv_b.vectors.vy_full,
                        &field_uv_f.vectors.vy_full,
                        &field_uv_b.mask_full,
                        &field_uv_f.mask_full,
                        self.v_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        self.time256,
                        self.mvbw_data.pel,
                    );
                }
            }
        }

        Ok(dst.into())
    }

    fn blended_fallback<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        src: &FrameRef<'core>,
        reference: &FrameRef<'core>,
    ) -> Result<FrameRef<'core>> {
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowInter: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(src), self.info.format, resolution)
        };

        for plane in 0..self.info.format.plane_count() {
            let width = dst.width(plane);
            let height = dst.height(plane);
            let dst_stride = dst.stride(plane) / size_of::<T>();
            let src_stride = src.stride(plane) / size_of::<T>();
            let ref_stride = reference.stride(plane) / size_of::<T>();
            let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
            let src_plane = plane_with_padding::<T>(src, plane)?;
            let ref_plane = plane_with_padding::<T>(reference, plane)?;

            blend_plane(
                dst_plane,
                src_plane,
                ref_plane,
                dst_stride,
                src_stride,
                ref_stride,
                width,
                height,
                self.time256,
            );
        }

        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for FlowInter<'core> {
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
        let off = self.mvbw_data.delta_frame;
        let future = n + off as usize;

        // COMPAT: Match C request pattern so first-pass usability and fallback
        // paths request exact same frames in same stage.
        if future < self.info.num_frames {
            self.mvfw.request_frame_filter(context, n);
            self.mvfw.request_frame_filter(context, future);
            self.mvbw.request_frame_filter(context, n);
            self.mvbw.request_frame_filter(context, future);
            self.finest.request_frame_filter(context, n);
            self.finest.request_frame_filter(context, future);
        }

        self.node.request_frame_filter(context, n);
        self.node
            .request_frame_filter(context, future.min(self.info.num_frames - 1));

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
            _ => bail!("FlowInter: does not support clips greater than 16 bits"),
        })
    }
}
