#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    format::ColorFamily,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        mv_analyse::PROP_VECTORS,
        validation_common::{
            SuperClipProps, constant_super_resolution, validate_standard_input,
            validate_vector_super_geometry,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, Subpel},
    resize::SimpleResize,
    util::{Pixel, plane_with_padding, plane_with_padding_mut},
};
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;

use super::mv_flow_shared::{
    build_flow_vector_geometry, check_and_pad_small_vectors, finest_or_super,
    make_vector_small_masks, read_flow_super_props, read_flow_vector_data,
    vector_small_mask_y_to_uv,
};

enum FlowMode {
    Fetch,
    Shift,
}

impl TryFrom<i64> for FlowMode {
    type Error = anyhow::Error;

    fn try_from(value: i64) -> Result<Self> {
        match value {
            0 => Ok(Self::Fetch),
            1 => Ok(Self::Shift),
            _ => bail!("Flow: mode must be 0 or 1."),
        }
    }
}

pub struct Flow<'core> {
    clip: Node<'core>,
    info: VideoInfo<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    finest: Node<'core>,
    mode: FlowMode,
    fields: bool,
    thscd1: u64,
    thscd2: u64,
    tff: Option<bool>,
    time256: i32,
    blk_x_padded: NonZeroUsize,
    blk_y_padded: NonZeroUsize,
    width_uv: NonZeroUsize,
    height_uv: NonZeroUsize,
    h_padding_uv: usize,
    v_padding_uv: usize,
    vector_pitch: NonZeroUsize,
    vector_pitch_uv: NonZeroUsize,
    pixel_max: u32,
    upsizer: SimpleResize,
    upsizer_uv: Option<SimpleResize>,
}

fn flow_fetch<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    reference: &[T],
    ref_stride: usize,
    ref_origin_offset: isize,
    vx_full: &[i16],
    vy_full: &[i16],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    let pel_log = pel.log();

    for y in 0..height {
        for x in 0..width {
            let vx = ((*semisafe_get(vx_full, y * vector_pitch + x) as i32) * time256 + 128) >> 8;
            let vy = ((*semisafe_get(vy_full, y * vector_pitch + x) as i32) * time256 + 128) >> 8;
            let row_base = ((y * ref_stride) << pel_log) as isize;
            let src_index = ref_origin_offset
                + row_base
                + vy as isize * ref_stride as isize
                + vx as isize
                + (x << pel_log) as isize;
            let src_index =
                usize::try_from(src_index).expect("flow fetch index must stay within padded plane");
            *semisafe_get_mut(dst, y * dst_stride + x) = *semisafe_get(reference, src_index);
        }
    }
}

fn flow_shift<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    reference: &[T],
    ref_stride: usize,
    ref_origin_offset: isize,
    vx_full: &[i16],
    vy_full: &[i16],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    let pel_log = pel.log();
    let rounding = 128_i32 << pel_log;
    let shift = 8 + pel_log;

    for y in 0..height {
        for x in 0..width {
            let vx = (-(*semisafe_get(vx_full, y * vector_pitch + x) as i32) * time256 + rounding)
                >> shift;
            let vy = (-(*semisafe_get(vy_full, y * vector_pitch + x) as i32) * time256 + rounding)
                >> shift;
            let href = y as i32 + vy;
            let wref = x as i32 + vx;
            if (0..height as i32).contains(&href) && (0..width as i32).contains(&wref) {
                let dst_index = href as usize * dst_stride + wref as usize;
                let src_index = ref_origin_offset
                    + ((y * ref_stride) << pel_log) as isize
                    + (x << pel_log) as isize;
                let src_index = usize::try_from(src_index)
                    .expect("flow shift source index must stay within padded plane");
                *semisafe_get_mut(dst, dst_index) = *semisafe_get(reference, src_index);
            }
        }
    }
}

impl<'core> Flow<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        vectors: Node<'core>,
        time: Option<f64>,
        mode: Option<i64>,
        fields: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let time = time.unwrap_or(100.0);
        let mode = mode.map_or(Ok(FlowMode::Fetch), FlowMode::try_from)?;
        let fields = fields.is_some_and(|value| value > 0);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);
        let tff = tff.map(|value| value > 0);

        ensure!(
            (0.0..=100.0).contains(&time),
            "Flow: time must be between 0.0 and 100.0 (inclusive)."
        );

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "Flow")?;
        let vectors_data = read_flow_vector_data(&vectors, "Flow", "vectors")?;
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "Flow")?;

        let super_width = constant_super_resolution(super_clip, "Flow")?.width;
        let finest = finest_or_super(api, core, super_clip, vectors_data.pel)?;

        let info = clip.info();
        let format = info.format;
        validate_standard_input(info, "Flow")?;

        let super_props = SuperClipProps::geometry_only(super_height, super_hpad, super_pel);
        validate_vector_super_geometry(&vectors_data, &super_props, super_width, None, "Flow")?;
        let geometry = build_flow_vector_geometry(
            &vectors_data,
            format.color_family() != ColorFamily::Gray,
            "Flow",
        )?;
        let pixel_max = (1u32 << format.bits_per_sample()) - 1;

        Ok(Self {
            clip,
            info,
            vectors,
            vectors_data,
            finest,
            mode,
            fields,
            thscd1,
            thscd2,
            tff,
            time256: (time * 256.0 / 100.0) as i32,
            blk_x_padded: geometry.blk_x_padded,
            blk_y_padded: geometry.blk_y_padded,
            width_uv: geometry.width_uv,
            height_uv: geometry.height_uv,
            h_padding_uv: vectors_data.h_padding / geometry.x_ratio_uv.get(),
            v_padding_uv: vectors_data.v_padding / geometry.y_ratio_uv.get(),
            vector_pitch: geometry.vector_pitch,
            vector_pitch_uv: geometry.vector_pitch_uv,
            pixel_max,
            upsizer: geometry.upsizer,
            upsizer_uv: geometry.upsizer_uv,
        })
    }

    const fn nref(&self, n: usize) -> isize {
        let offset = self.vectors_data.delta_frame;
        if offset > 0 {
            if self.vectors_data.is_backward {
                n as isize + offset
            } else {
                n as isize - offset
            }
        } else {
            -offset
        }
    }

    fn resolve_field_shift(
        &self,
        n: usize,
        nref: isize,
        src: &FrameRef<'core>,
        ref_: &FrameRef<'core>,
    ) -> Result<i16> {
        if !(self.fields && self.vectors_data.pel > Subpel::Full && ((nref - n as isize) % 2 != 0))
        {
            return Ok(0);
        }

        let mut src_top_field = match src.props().get_int("_Field") {
            Ok(field) => field > 0,
            Err(_) if self.tff.is_none() => {
                bail!(
                    "Flow: _Field property not found in super frame. Therefore, you must pass `tff` argument."
                )
            }
            Err(_) => false,
        };
        if let Some(tff) = self.tff {
            src_top_field = ((if tff { 1_usize } else { 0 }) ^ (n % 2)) > 0;
        }

        let mut ref_top_field = match ref_.props().get_int("_Field") {
            Ok(field) => field > 0,
            Err(_) if self.tff.is_none() => {
                bail!(
                    "Flow: _Field property not found in super frame. Therefore, you must pass `tff` argument."
                )
            }
            Err(_) => false,
        };
        if let Some(tff) = self.tff {
            ref_top_field = ((if tff { 1_isize } else { 0 }) ^ (nref % 2)) > 0;
        }

        Ok(if src_top_field && !ref_top_field {
            self.vectors_data.pel as i16 / 2
        } else if ref_top_field && !src_top_field {
            -(self.vectors_data.pel as i16 / 2)
        } else {
            0
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_flow::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let nref = self.nref(n);

        let vectors = self
            .vectors
            .get_frame_filter(context, n)
            .expect("frame is present");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(vectors.props().get_data(PROP_VECTORS)?)?;
        drop(vectors);

        if !fake_gop.is_usable(self.thscd1, self.thscd2) {
            return Ok(self
                .clip
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let nref_usize = usize::try_from(nref).expect("usable vectors imply in-range ref frame");
        let ref_ = self
            .finest
            .get_frame_filter(context, nref_usize)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("Flow: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&ref_), self.info.format, resolution)
        };

        let (mut vx_small_y, mut vy_small_y) = make_vector_small_masks(
            &fake_gop,
            self.vectors_data.blk_x.get(),
            self.vectors_data.blk_y.get(),
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
        );

        check_and_pad_small_vectors(
            &mut vx_small_y,
            &mut vy_small_y,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.vectors_data.blk_x.get(),
            self.vectors_data.blk_y.get(),
        );

        let field_shift = if self.fields && self.vectors_data.pel > Subpel::Full {
            let src = self
                .finest
                .get_frame_filter(context, n)
                .expect("frame is present");
            let shift = self.resolve_field_shift(n, nref, &src, &ref_)?;
            drop(src);
            shift
        } else {
            0
        };

        if field_shift != 0 {
            for value in &mut vy_small_y {
                *value += field_shift;
            }
        }

        let vx_full_y =
            self.upsizer
                .resize_i16_to_vec(self.vector_pitch, &vx_small_y, self.blk_x_padded, true);
        let vy_full_y = self.upsizer.resize_i16_to_vec(
            self.vector_pitch,
            &vy_small_y,
            self.blk_x_padded,
            false,
        );

        {
            let ref_stride = ref_.stride(0) / size_of::<T>();
            let dst_stride = dst.stride(0) / size_of::<T>();
            let ref_origin_offset =
                (ref_stride * self.vectors_data.v_padding * self.vectors_data.pel as usize
                    + self.vectors_data.h_padding * self.vectors_data.pel as usize)
                    as isize;
            let dst_plane = plane_with_padding_mut::<T>(&mut dst, 0)?;
            let ref_plane = plane_with_padding::<T>(&ref_, 0)?;

            if matches!(self.mode, FlowMode::Shift) {
                dst_plane.fill(T::from_u32_or_max_value(self.pixel_max));
            }

            match self.mode {
                FlowMode::Fetch => flow_fetch(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    ref_origin_offset,
                    &vx_full_y,
                    &vy_full_y,
                    self.vector_pitch.get(),
                    self.vectors_data.width.get(),
                    self.vectors_data.height.get(),
                    self.time256,
                    self.vectors_data.pel,
                ),
                FlowMode::Shift => flow_shift(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    ref_origin_offset,
                    &vx_full_y,
                    &vy_full_y,
                    self.vector_pitch.get(),
                    self.vectors_data.width.get(),
                    self.vectors_data.height.get(),
                    self.time256,
                    self.vectors_data.pel,
                ),
            }
        }

        if let Some(upsizer_uv) = &self.upsizer_uv {
            let vx_small_uv =
                vector_small_mask_y_to_uv(&vx_small_y, self.vectors_data.x_ratio_uv.get() as usize);
            let vy_small_uv =
                vector_small_mask_y_to_uv(&vy_small_y, self.vectors_data.y_ratio_uv.get() as usize);

            let vx_full_uv = upsizer_uv.resize_i16_to_vec(
                self.vector_pitch_uv,
                &vx_small_uv,
                self.blk_x_padded,
                true,
            );
            let vy_full_uv = upsizer_uv.resize_i16_to_vec(
                self.vector_pitch_uv,
                &vy_small_uv,
                self.blk_x_padded,
                false,
            );

            for plane in [1_usize, 2] {
                let ref_stride = ref_.stride(plane) / size_of::<T>();
                let dst_stride = dst.stride(plane) / size_of::<T>();
                let ref_origin_offset =
                    (ref_stride * self.v_padding_uv * self.vectors_data.pel as usize
                        + self.h_padding_uv * self.vectors_data.pel as usize)
                        as isize;
                let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
                let ref_plane = plane_with_padding::<T>(&ref_, plane)?;

                if matches!(self.mode, FlowMode::Shift) {
                    dst_plane.fill(T::from_u32_or_max_value(self.pixel_max));
                }

                match self.mode {
                    FlowMode::Fetch => flow_fetch(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        ref_origin_offset,
                        &vx_full_uv,
                        &vy_full_uv,
                        self.vector_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        self.time256,
                        self.vectors_data.pel,
                    ),
                    FlowMode::Shift => flow_shift(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        ref_origin_offset,
                        &vx_full_uv,
                        &vy_full_uv,
                        self.vector_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        self.time256,
                        self.vectors_data.pel,
                    ),
                }
            }
        }

        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for Flow<'core> {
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
        let nref = self.nref(n);

        self.vectors.request_frame_filter(context, n);

        if let Ok(nref) = usize::try_from(nref)
            && nref < self.info.num_frames
        {
            if n < nref {
                self.clip.request_frame_filter(context, n);
                self.finest.request_frame_filter(context, n);
                self.finest.request_frame_filter(context, nref);
            } else {
                // reverse order
                self.finest.request_frame_filter(context, nref);
                self.finest.request_frame_filter(context, n);
                self.clip.request_frame_filter(context, n);
            }
        }

        self.clip.request_frame_filter(context, n);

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
            _ => bail!("Flow: does not support clips greater than 16 bits"),
        })
    }
}
