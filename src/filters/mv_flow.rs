#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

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
    height_padded: NonZeroUsize,
    height_padded_uv: NonZeroUsize,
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

fn read_flow_super_props<'core>(super_clip: &Node<'core>) -> Result<(NonZeroUsize, usize, Subpel)> {
    let evil = match super_clip.get_frame(0) {
        Ok(frame) => frame,
        Err(err) => {
            bail!("Flow: failed to retrieve first frame from super clip. Error message: {err}")
        }
    };

    let props = evil.props();
    let missing = "Flow: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?";
    let invalid = "Flow: parameters from super clip appear to be wrong.";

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

fn make_vector_small_masks(
    fake_gop: &FakeGroupOfPlanes,
    blk_x: usize,
    blk_y: usize,
    blk_x_padded: usize,
    blk_y_padded: usize,
) -> (Vec<i16>, Vec<i16>) {
    let mut vx = vec![0; blk_x_padded * blk_y_padded];
    let mut vy = vec![0; blk_x_padded * blk_y_padded];

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            *get_dbg_mut(&mut vx, bx + by * blk_x_padded) = block.vector.x as i16;
            *get_dbg_mut(&mut vy, bx + by * blk_x_padded) = block.vector.y as i16;
        }
    }

    (vx, vy)
}

fn check_and_pad_small_vectors(
    vx_small: &mut [i16],
    vy_small: &mut [i16],
    blk_x_padded: usize,
    blk_y_padded: usize,
    blk_x: usize,
    blk_y: usize,
) {
    if blk_x_padded > blk_x {
        for row in 0..blk_y {
            let vx_right = (*get_dbg(vx_small, row * blk_x_padded + blk_x - 1)).min(0);
            let vy_right = *get_dbg(vy_small, row * blk_x_padded + blk_x - 1);
            for col in blk_x..blk_x_padded {
                *get_dbg_mut(vx_small, row * blk_x_padded + col) = vx_right;
                *get_dbg_mut(vy_small, row * blk_x_padded + col) = vy_right;
            }
        }
    }

    if blk_y_padded > blk_y {
        for col in 0..blk_x_padded {
            let vx_bottom = *get_dbg(vx_small, blk_x_padded * (blk_y - 1) + col);
            let vy_bottom = (*get_dbg(vy_small, blk_x_padded * (blk_y - 1) + col)).min(0);
            for row in blk_y..blk_y_padded {
                *get_dbg_mut(vx_small, blk_x_padded * row + col) = vx_bottom;
                *get_dbg_mut(vy_small, blk_x_padded * row + col) = vy_bottom;
            }
        }
    }
}

fn vector_small_mask_y_to_uv(v_small_y: &[i16], ratio_uv: usize) -> Vec<i16> {
    v_small_y
        .iter()
        .map(|value| if ratio_uv == 2 { *value >> 1 } else { *value })
        .collect()
}

fn flow_fetch<T: PixelInt>(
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
            let vx = ((*get_dbg(vx_full, y * vector_pitch + x) as i32) * time256 + 128) >> 8;
            let vy = ((*get_dbg(vy_full, y * vector_pitch + x) as i32) * time256 + 128) >> 8;
            let row_base = ((y * ref_stride) << pel_log) as isize;
            let src_index = ref_origin_offset
                + row_base
                + vy as isize * ref_stride as isize
                + vx as isize
                + (x << pel_log) as isize;
            let src_index =
                usize::try_from(src_index).expect("flow fetch index must stay within padded plane");
            *get_dbg_mut(dst, y * dst_stride + x) = *get_dbg(reference, src_index);
        }
    }
}

fn flow_shift<T: PixelInt>(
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
            let vx =
                (-(*get_dbg(vx_full, y * vector_pitch + x) as i32) * time256 + rounding) >> shift;
            let vy =
                (-(*get_dbg(vy_full, y * vector_pitch + x) as i32) * time256 + rounding) >> shift;
            let href = y as i32 + vy;
            let wref = x as i32 + vx;
            if (0..height as i32).contains(&href) && (0..width as i32).contains(&wref) {
                let dst_index = href as usize * dst_stride + wref as usize;
                let src_index = ref_origin_offset
                    + ((y * ref_stride) << pel_log) as isize
                    + (x << pel_log) as isize;
                let src_index = usize::try_from(src_index)
                    .expect("flow shift source index must stay within padded plane");
                *get_dbg_mut(dst, dst_index) = *get_dbg(reference, src_index);
            }
        }
    }
}

impl<'core> Flow<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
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

        let (super_height, super_hpad, super_pel) = read_flow_super_props(&super_clip)?;
        let vectors_data = MVAnalysisData::from_vector_clip(&vectors, "Flow", "vectors")?;
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "Flow")?;

        let super_info = super_clip.info();
        let super_width = match super_info.resolution {
            Property::Variable => bail!("super clip from mv.Super must be constant"),
            Property::Constant(resolution) => resolution.width,
        };

        let finest = if vectors_data.pel == Subpel::Full {
            super_clip
        } else {
            let plugin = core
                .get_plugin_by_id(PLUGIN_IDENTIFIER)?
                .expect("our own plugin should exist");
            let mut args = OwnedMap::new(api);
            args.set_node("super_clip", &super_clip)?;
            let finest = plugin.invoke("Finest", &args)?;
            finest.get_video_node("clip")?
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
                "Flow: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            );
        }

        let vectors_super_width = super_hpad
            .checked_mul(2)
            .and_then(|padding| super_width.checked_sub(padding))
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;

        if vectors_data.height != super_height
            || vectors_data.width.get() != vectors_super_width
            || vectors_data.pel != super_pel
        {
            bail!("Flow: wrong source or super clip frame size.");
        }

        let mut blk_x_padded = vectors_data.blk_x.get();
        while blk_x_padded * (vectors_data.blk_size_x.get() - vectors_data.overlap_x)
            + vectors_data.overlap_x
            < vectors_data.width.get()
        {
            blk_x_padded += 1;
        }

        let mut blk_y_padded = vectors_data.blk_y.get();
        while blk_y_padded * (vectors_data.blk_size_y.get() - vectors_data.overlap_y)
            + vectors_data.overlap_y
            < vectors_data.height.get()
        {
            blk_y_padded += 1;
        }

        let blk_x_padded = NonZeroUsize::new(blk_x_padded)
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let blk_y_padded = NonZeroUsize::new(blk_y_padded)
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;

        let width_padded = NonZeroUsize::new(
            blk_x_padded.get() * (vectors_data.blk_size_x.get() - vectors_data.overlap_x)
                + vectors_data.overlap_x,
        )
        .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;

        let height_padded = NonZeroUsize::new(
            blk_y_padded.get() * (vectors_data.blk_size_y.get() - vectors_data.overlap_y)
                + vectors_data.overlap_y,
        )
        .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;

        let x_ratio_uv = NonZeroUsize::from(vectors_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(vectors_data.y_ratio_uv);

        let width_padded_uv = NonZeroUsize::new(width_padded.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let height_padded_uv = NonZeroUsize::new(height_padded.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let width_uv = NonZeroUsize::new(vectors_data.width.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let height_uv = NonZeroUsize::new(vectors_data.height.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;

        let vector_pitch = NonZeroUsize::new((width_padded.get() + 15) & !15)
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let vector_pitch_uv = NonZeroUsize::new((width_padded_uv.get() + 15) & !15)
            .ok_or_else(|| anyhow!("Flow: wrong source or super clip frame size."))?;
        let pixel_max = (1u32 << format.bits_per_sample()) - 1;

        let upsizer = SimpleResize::new(
            width_padded,
            height_padded,
            blk_x_padded,
            blk_y_padded,
            vectors_data.width,
            vectors_data.height,
            vectors_data.pel,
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
                vectors_data.pel,
            ))
        };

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
            blk_x_padded,
            blk_y_padded,
            height_padded,
            height_padded_uv,
            width_uv,
            height_uv,
            h_padding_uv: vectors_data.h_padding / x_ratio_uv.get(),
            v_padding_uv: vectors_data.v_padding / y_ratio_uv.get(),
            vector_pitch,
            vector_pitch_uv,
            pixel_max,
            upsizer,
            upsizer_uv,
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

    #[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
    fn get_frame_internal<T: PixelInt>(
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

        let mut vx_full_y = vec![0i16; self.vector_pitch.get() * self.height_padded.get()];
        let mut vy_full_y = vec![0i16; self.vector_pitch.get() * self.height_padded.get()];
        self.upsizer.resize_i16(
            &mut vx_full_y,
            self.vector_pitch,
            &vx_small_y,
            self.blk_x_padded,
            true,
        );
        self.upsizer.resize_i16(
            &mut vy_full_y,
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

            let mut vx_full_uv =
                vec![0i16; self.vector_pitch_uv.get() * self.height_padded_uv.get()];
            let mut vy_full_uv =
                vec![0i16; self.vector_pitch_uv.get() * self.height_padded_uv.get()];
            upsizer_uv.resize_i16(
                &mut vx_full_uv,
                self.vector_pitch_uv,
                &vx_small_uv,
                self.blk_x_padded,
                true,
            );
            upsizer_uv.resize_i16(
                &mut vy_full_uv,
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
