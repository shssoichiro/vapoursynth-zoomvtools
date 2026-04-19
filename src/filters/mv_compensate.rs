use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    api::API,
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::Property,
    video_info::VideoInfo,
};

use crate::{
    copy::{CopyFn, select_copy},
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    mv_gof::MVGroupOfFrames,
    mv_plane::MVPlane,
    overlaps::{OverlapWindows, OverlapsFn, ToPixelsFn, select_overlaps, select_to_pixels},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MVPlaneSet, SceneChangeBehavior, Subpel},
    util::{PixelInt, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut, vs_bitblt},
};

pub struct Compensate<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    sc_behavior: SceneChangeBehavior,
    thsad: u64,
    fields: bool,
    scd1: u64,
    scd2: u64,
    tff: Option<bool>,
    super_clip: Node<'core>,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: Subpel,
    super_mode_yuv: MVPlaneSet,
    super_levels: usize,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    dest_temp_stride_bytes: NonZeroUsize,
    dest_temp_stride_bytes_uv: NonZeroUsize,
    super_info: VideoInfo<'core>,
    over_wins: Option<OverlapWindows>,
    over_wins_uv: Option<OverlapWindows>,
    time256: i32,
    functions: CompensateFunctions,
}

struct CompensateFunctions {
    overlaps: OverlapsFn,
    blit: CopyFn,
    overlaps_uv: OverlapsFn,
    blit_uv: CopyFn,
    to_pixels: ToPixelsFn,
}

impl<'core> Compensate<'core> {
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        vectors: Node<'core>,
        scbehavior: Option<i64>,
        thsad: Option<i64>,
        fields: Option<i64>,
        time: Option<f64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let sc_behavior = match scbehavior {
            Some(sc) => SceneChangeBehavior::try_from(sc)?,
            None => SceneChangeBehavior::default(),
        };
        let thsad = thsad.unwrap_or(10000) as u64;
        let fields = fields.is_some_and(|fields| fields > 0);
        let tff = tff.map(|tff| tff > 0);
        let time = time.map_or(100.0, |time| time) as f32;
        let mut scd1 = thscd1.map_or(MV_DEFAULT_SCD1, |scd| scd as u64);
        let mut scd2 = thscd2.map_or(MV_DEFAULT_SCD2, |scd| scd as u64);

        if !(0.0..=100.0).contains(&time) {
            bail!("Compensate: time must be between 0.0 and 100.0 (inclusive).");
        }

        // I like that this is called `evil`, but I don't really know a better way to handle it.
        let evil = match super_clip.get_frame(0) {
            Ok(frame) => frame,
            Err(e) => {
                bail!(
                    "Compensate: failed to retrieve first frame from super clip. Error message: \
                     {e}"
                );
            }
        };
        let super_props = evil.props();
        let super_props_err = "Compensate: required properties not found in first frame of super \
                               clip. Maybe clip didn't come from mv.Super? Was the first frame \
                               trimmed away?";
        let super_props_err2 = "Compensate: parameters from super clip appear to be wrong.";
        let super_height = NonZeroUsize::new(
            usize::try_from(
                super_props
                    .get_int("Super_height")
                    .map_err(|_| anyhow!(super_props_err))?,
            )
            .map_err(|_| anyhow!(super_props_err2))?,
        )
        .ok_or_else(|| anyhow!(super_props_err2))?;
        let super_hpad = usize::try_from(
            super_props
                .get_int("Super_hpad")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_vpad = usize::try_from(
            super_props
                .get_int("Super_vpad")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_pel = Subpel::try_from(
            super_props
                .get_int("Super_pel")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_mode_yuv = MVPlaneSet::from_bits(
            u8::try_from(
                super_props
                    .get_int("Super_modeyuv")
                    .map_err(|_| anyhow!(super_props_err))?,
            )
            .map_err(|_| anyhow!(super_props_err2))?,
        )
        .ok_or_else(|| anyhow!(super_props_err2))?;
        let super_levels = usize::try_from(
            super_props
                .get_int("Super_levels")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;

        let vectors_data = MVAnalysisData::from_vector_clip(&vectors, "Compensate", "vectors")?;
        let scd1_old = scd1;
        vectors_data.scale_thscd(&mut scd1, &mut scd2, "Compensate")?;

        if fields && vectors_data.pel == Subpel::Full {
            bail!("Compensate: fields option requires pel > 1.");
        }

        // normalize to block SAD
        let thsad = thsad * scd1 / scd1_old;

        let info = clip.info();
        let format = info.format;
        let resolution = match info.resolution {
            Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            Property::Constant(res) => res,
        };
        if format.bits_per_sample() > 16
            || format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!(
                "Compensate: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with \
                 constant dimensions."
            );
        }

        let bytes_per_sample = format.bytes_per_sample() as usize;
        let dest_temp_stride_bytes =
            NonZeroUsize::new(((vectors_data.width.get() + 15) / 16) * 16 * bytes_per_sample * 2)
                .expect("cannot be zero");
        let dest_temp_stride_bytes_uv = NonZeroUsize::new(
            (((vectors_data.width.get() / vectors_data.x_ratio_uv.get() as usize) + 15) / 16)
                * 16
                * bytes_per_sample
                * 2,
        )
        .expect("cannot be zero");

        let super_info = super_clip.info();
        let super_resolution = match super_info.resolution {
            Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            Property::Constant(res) => res,
        };
        let super_width = super_resolution.width;
        if vectors_data.height != super_height
            || vectors_data.height.get() != resolution.height
            || vectors_data.width.get() != super_width - super_hpad * 2
            || vectors_data.width.get() != resolution.width
            || vectors_data.pel != super_pel
        {
            bail!("Compensate: wrong source or super clip frame size");
        }

        // SAFETY: dimensions cannot become 0 because min blk size is 4
        let blk_size_uv_x = unsafe {
            NonZeroUsize::new_unchecked(
                vectors_data.blk_size_x.get() / vectors_data.x_ratio_uv.get() as usize,
            )
        };
        // SAFETY: dimensions cannot become 0 because min blk size is 4
        let blk_size_uv_y = unsafe {
            NonZeroUsize::new_unchecked(
                vectors_data.blk_size_y.get() / vectors_data.y_ratio_uv.get() as usize,
            )
        };
        let (over_wins, over_wins_uv) = if vectors_data.overlap_x > 0 || vectors_data.overlap_y > 0
        {
            let over_wins = Some(OverlapWindows::new(
                vectors_data.blk_size_x,
                vectors_data.blk_size_y,
                vectors_data.overlap_x,
                vectors_data.overlap_y,
            ));
            let over_wins_uv = super_mode_yuv.contains(MVPlaneSet::UVPLANES).then(|| {
                OverlapWindows::new(
                    blk_size_uv_x,
                    blk_size_uv_y,
                    vectors_data.overlap_x / vectors_data.x_ratio_uv.get() as usize,
                    vectors_data.overlap_y / vectors_data.y_ratio_uv.get() as usize,
                )
            });
            (over_wins, over_wins_uv)
        } else {
            (None, None)
        };

        let time256 = (time * 256.0 / 100.0) as i32;
        let functions = Self::select_functions(
            vectors_data.blk_size_x,
            vectors_data.blk_size_y,
            blk_size_uv_x,
            blk_size_uv_y,
            vectors_data.bits_per_sample,
        );

        Ok(Compensate {
            node: clip,
            info,
            sc_behavior,
            thsad,
            fields,
            scd1,
            scd2,
            tff,
            super_clip,
            super_hpad,
            super_vpad,
            super_pel,
            super_mode_yuv,
            super_levels,
            vectors,
            vectors_data,
            dest_temp_stride_bytes,
            dest_temp_stride_bytes_uv,
            super_info,
            over_wins,
            over_wins_uv,
            time256,
            functions,
        })
    }

    #[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
    fn get_frame_internal<T: PixelInt>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let mut src = self
            .super_clip
            .get_frame_filter(context, n)
            .expect("frame is present");
        // SAFETY: we populate the frame contents before returning the frame
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(
                core,
                Some(&src),
                self.info.format,
                match self.info.resolution {
                    Property::Constant(res) => res,
                    Property::Variable => bail!("variable resolution not supported"),
                },
            )
        };

        let mvs = self
            .vectors
            .get_frame_filter(context, n)
            .expect("vectors are present");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        let mv_props = mvs.props();
        fake_gop.update(mv_props.get_data(PROP_VECTORS)?)?;
        drop(mvs);

        let nref = if self.vectors_data.delta_frame > 0 {
            let off = if self.vectors_data.is_backward { 1 } else { -1 };
            let off = off * self.vectors_data.delta_frame;
            n as isize + off
        } else {
            -self.vectors_data.delta_frame
        };
        let x_ratio_uv = self.vectors_data.x_ratio_uv.get() as usize;
        let y_ratio_uv = self.vectors_data.y_ratio_uv.get() as usize;
        let width = self.vectors_data.width;
        // SAFETY: chroma size can't be 0
        let width_uv = unsafe { NonZeroUsize::new_unchecked(width.get() / x_ratio_uv) };
        let height = self.vectors_data.height;
        // SAFETY: chroma size can't be 0
        let height_uv = unsafe { NonZeroUsize::new_unchecked(height.get() / y_ratio_uv) };
        let overlap_x = self.vectors_data.overlap_x;
        let overlap_x_uv = overlap_x / x_ratio_uv;
        let overlap_y = self.vectors_data.overlap_y;
        let overlap_y_uv = overlap_y / y_ratio_uv;
        let blk_size_x = self.vectors_data.blk_size_x;
        // SAFETY: block size can't be 0
        let blk_size_x_uv = unsafe { NonZeroUsize::new_unchecked(blk_size_x.get() / x_ratio_uv) };
        let blk_size_y = self.vectors_data.blk_size_y;
        // SAFETY: block size can't be 0
        let blk_size_y_uv = unsafe { NonZeroUsize::new_unchecked(blk_size_y.get() / y_ratio_uv) };
        let blk_x = self.vectors_data.blk_x;
        let blk_y = self.vectors_data.blk_y;
        let th_sad = self.thsad;
        let dest_temp_stride_bytes = self.dest_temp_stride_bytes;
        let dest_temp_stride_bytes_uv = self.dest_temp_stride_bytes_uv;
        let super_mode_yuv = self.super_mode_yuv;
        let pel = self.vectors_data.pel;
        let pel_i32 = pel as i32;
        let x_ratio_uv_i32 = x_ratio_uv as i32;
        let y_ratio_uv_i32 = y_ratio_uv as i32;
        let h_padding = self.vectors_data.h_padding;
        let h_padding_uv = h_padding / x_ratio_uv;
        let v_padding = self.vectors_data.v_padding;
        let v_padding_uv = v_padding / y_ratio_uv;
        let sc_behavior = self.sc_behavior;
        let fields = self.fields;
        let time256 = self.time256;

        // SAFETY: cannot be zero
        let bits_per_sample =
            unsafe { NonZeroU8::new_unchecked(self.super_info.format.bits_per_sample()) };

        // SAFETY: cannot be zero
        let width_b = unsafe {
            NonZeroUsize::new_unchecked(blk_x.get() * (blk_size_x.get() - overlap_x) + overlap_x)
        };
        // SAFETY: cannot be zero
        let width_b_uv = unsafe { NonZeroUsize::new_unchecked(width_b.get() / x_ratio_uv) };
        // SAFETY: cannot be zero
        let height_b = unsafe {
            NonZeroUsize::new_unchecked(blk_y.get() * (blk_size_y.get() - overlap_y) + overlap_y)
        };
        // SAFETY: cannot be zero
        let height_b_uv = unsafe { NonZeroUsize::new_unchecked(height_b.get() / y_ratio_uv) };

        let num_planes = if super_mode_yuv.contains(MVPlaneSet::UVPLANES) {
            3
        } else {
            1
        };

        let fgop_usable = fake_gop.is_usable(self.scd1, self.scd2);

        if fgop_usable {
            // No need to check nref because nref is always in range when fgop is usable.
            let ref_ = self
                .super_clip
                .get_frame_filter(context, nref as usize)
                .expect("frame is present");

            // SAFETY: strides cannot be zero
            let dest_strides_bytes = unsafe {
                (
                    NonZeroUsize::new_unchecked(dest.stride(0)),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(dest.stride(1))),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(dest.stride(2))),
                )
            };
            // SAFETY: strides cannot be zero
            let src_strides_bytes = unsafe {
                (
                    NonZeroUsize::new_unchecked(src.stride(0)),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(src.stride(1))),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(src.stride(2))),
                )
            };
            // SAFETY: strides cannot be zero
            let ref_strides_bytes = unsafe {
                (
                    NonZeroUsize::new_unchecked(ref_.stride(0)),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(ref_.stride(1))),
                    (num_planes > 1).then(|| NonZeroUsize::new_unchecked(ref_.stride(2))),
                )
            };

            // SAFETY: byte strides are non-zero and divisible by pixel size.
            let dest_strides_pixels = unsafe {
                (
                    NonZeroUsize::new_unchecked(dest_strides_bytes.0.get() / size_of::<T>()),
                    dest_strides_bytes
                        .1
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                    dest_strides_bytes
                        .2
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                )
            };
            // SAFETY: byte strides are non-zero and divisible by pixel size.
            let src_strides_pixels = unsafe {
                (
                    NonZeroUsize::new_unchecked(src_strides_bytes.0.get() / size_of::<T>()),
                    src_strides_bytes
                        .1
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                    src_strides_bytes
                        .2
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                )
            };
            // SAFETY: byte strides are non-zero and divisible by pixel size.
            let ref_strides_pixels = unsafe {
                (
                    NonZeroUsize::new_unchecked(ref_strides_bytes.0.get() / size_of::<T>()),
                    ref_strides_bytes
                        .1
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                    ref_strides_bytes
                        .2
                        .map(|stride| NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())),
                )
            };

            let mut ref_gof = MVGroupOfFrames::new(
                self.super_levels,
                width,
                height,
                self.super_pel,
                self.super_hpad,
                self.super_vpad,
                super_mode_yuv,
                self.vectors_data.x_ratio_uv,
                self.vectors_data.y_ratio_uv,
                self.vectors_data.bits_per_sample,
                ref_strides_pixels,
                self.super_clip.info().format,
            )?;
            let mut src_gof = MVGroupOfFrames::new(
                self.super_levels,
                width,
                height,
                self.super_pel,
                self.super_hpad,
                self.super_vpad,
                super_mode_yuv,
                self.vectors_data.x_ratio_uv,
                self.vectors_data.y_ratio_uv,
                self.vectors_data.bits_per_sample,
                src_strides_pixels,
                self.super_clip.info().format,
            )?;
            ref_gof.update(ref_strides_pixels);
            src_gof.update(src_strides_pixels);

            let ref_planes = &get_dbg(&ref_gof.frames, 0).planes;
            let src_planes = &get_dbg(&src_gof.frames, 0).planes;

            let field_shift = if fields && pel > Subpel::Full && ((nref - n as isize) % 2 != 0) {
                let mut src_top_field = false;
                let props = src.props();
                let src_field = props.get_int("_Field");
                match src_field {
                    Ok(tff) => {
                        src_top_field = tff > 0;
                    }
                    Err(_) => {
                        if self.tff.is_none() {
                            bail!(
                                "Compensate: _Field property not found in input frame. Therefore, \
                                 you must pass `tff` argument."
                            );
                        }
                    }
                }

                if let Some(tff) = self.tff {
                    src_top_field = (tff as usize ^ (n % 2)) > 0;
                }

                let mut ref_top_field = false;
                let props = ref_.props();
                let ref_field = props.get_int("_Field");
                match ref_field {
                    Ok(tff) => {
                        ref_top_field = tff > 0;
                    }
                    Err(_) => {
                        if self.tff.is_none() {
                            bail!(
                                "Compensate: _Field property not found in input frame. Therefore, \
                                 you must pass `tff` argument."
                            );
                        }
                    }
                }
                if let Some(tff) = self.tff {
                    ref_top_field = (tff as isize ^ (nref % 2)) > 0;
                }

                // vertical shift of fields for fieldbased video at finest level pel2
                if src_top_field && !ref_top_field {
                    pel as i32 / 2
                } else if ref_top_field && !src_top_field {
                    -(pel as i32 / 2)
                } else {
                    0
                }
            } else {
                0
            };

            if overlap_x == 0 && overlap_y == 0 {
                for plane in 0..num_planes {
                    match plane {
                        0 => {
                            self.plane_loop_no_overlap::<T, 0>(
                                blk_size_x,
                                blk_size_y,
                                blk_x,
                                blk_y,
                                get_dbg(src_planes, 0),
                                plane_with_padding::<T>(&src, 0)?,
                                get_dbg(ref_planes, 0),
                                plane_with_padding::<T>(&ref_, 0)?,
                                plane_with_padding_mut::<T>(&mut dest, 0)?,
                                dest_strides_bytes.0,
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                            );
                        }
                        1 => {
                            self.plane_loop_no_overlap::<T, 1>(
                                blk_size_x_uv,
                                blk_size_y_uv,
                                blk_x,
                                blk_y,
                                get_dbg(src_planes, 1),
                                plane_with_padding::<T>(&src, 1)?,
                                get_dbg(ref_planes, 1),
                                plane_with_padding::<T>(&ref_, 1)?,
                                plane_with_padding_mut::<T>(&mut dest, 1)?,
                                dest_strides_bytes.1.expect("should have chroma planes"),
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                            );
                        }
                        2 => {
                            self.plane_loop_no_overlap::<T, 2>(
                                blk_size_x_uv,
                                blk_size_y_uv,
                                blk_x,
                                blk_y,
                                get_dbg(src_planes, 2),
                                plane_with_padding::<T>(&src, 2)?,
                                get_dbg(ref_planes, 2),
                                plane_with_padding::<T>(&ref_, 2)?,
                                plane_with_padding_mut::<T>(&mut dest, 2)?,
                                dest_strides_bytes.2.expect("should have chroma planes"),
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                            );
                        }
                        _ => unreachable!(),
                    }
                }
            } else {
                // overlap
                for plane in 0..num_planes {
                    match plane {
                        0 => {
                            self.plane_loop_overlap::<T, 0>(
                                height,
                                blk_size_x,
                                blk_size_y,
                                blk_x,
                                blk_y,
                                overlap_x,
                                overlap_y,
                                get_dbg(src_planes, 0),
                                plane_with_padding::<T>(&src, 0)?,
                                get_dbg(ref_planes, 0),
                                plane_with_padding::<T>(&ref_, 0)?,
                                plane_with_padding_mut::<T>(&mut dest, 0)?,
                                dest_strides_bytes.0,
                                dest_temp_stride_bytes,
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                                width_b,
                                height_b,
                                bits_per_sample,
                            );
                        }
                        1 => {
                            self.plane_loop_overlap::<T, 1>(
                                height_uv,
                                blk_size_x_uv,
                                blk_size_y_uv,
                                blk_x,
                                blk_y,
                                overlap_x_uv,
                                overlap_y_uv,
                                get_dbg(src_planes, 1),
                                plane_with_padding::<T>(&src, 1)?,
                                get_dbg(ref_planes, 1),
                                plane_with_padding::<T>(&ref_, 1)?,
                                plane_with_padding_mut::<T>(&mut dest, 1)?,
                                dest_strides_bytes.1.expect("has chroma plane"),
                                dest_temp_stride_bytes_uv,
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                                width_b_uv,
                                height_b_uv,
                                bits_per_sample,
                            );
                        }
                        2 => {
                            self.plane_loop_overlap::<T, 2>(
                                height_uv,
                                blk_size_x_uv,
                                blk_size_y_uv,
                                blk_x,
                                blk_y,
                                overlap_x_uv,
                                overlap_y_uv,
                                get_dbg(src_planes, 2),
                                plane_with_padding::<T>(&src, 2)?,
                                get_dbg(ref_planes, 2),
                                plane_with_padding::<T>(&ref_, 2)?,
                                plane_with_padding_mut::<T>(&mut dest, 2)?,
                                dest_strides_bytes.2.expect("has chroma plane"),
                                dest_temp_stride_bytes_uv,
                                &fake_gop,
                                pel,
                                pel_i32,
                                x_ratio_uv_i32,
                                y_ratio_uv_i32,
                                time256,
                                field_shift,
                                th_sad as i64,
                                width_b_uv,
                                height_b_uv,
                                bits_per_sample,
                            );
                        }
                        _ => unreachable!(),
                    }
                }
            }

            let (sc_src, sc_pitches) = match sc_behavior {
                SceneChangeBehavior::ReferenceFrame => (ref_, ref_strides_pixels),
                SceneChangeBehavior::CurrentFrame => (src, src_strides_pixels),
            };

            for plane in 0..num_planes {
                let cur_width = if plane == 0 { width } else { width_uv };
                let cur_width_b = if plane == 0 { width_b } else { width_b_uv };
                let cur_height = if plane == 0 { height } else { height_uv };
                let cur_height_b = if plane == 0 { height_b } else { height_b_uv };
                let cur_dest_stride_pixels = match plane {
                    0 => dest_strides_pixels.0,
                    1 => dest_strides_pixels.1.expect("has chroma"),
                    2 => dest_strides_pixels.2.expect("has chroma"),
                    _ => unreachable!(),
                };
                let cur_sc_stride_pixels = match plane {
                    0 => sc_pitches.0,
                    1 => sc_pitches.1.expect("has chroma"),
                    2 => sc_pitches.2.expect("has chroma"),
                    _ => unreachable!(),
                };
                let cur_h_padding = if plane == 0 { h_padding } else { h_padding_uv };
                let cur_v_padding = if plane == 0 { v_padding } else { v_padding_uv };

                // intentionally checks luma plane dimensiosn
                if width_b < width {
                    // padding of right non-covered region
                    vs_bitblt(
                        get_dbg_mut(
                            plane_with_padding_mut::<T>(&mut dest, plane)?,
                            cur_width_b.get()..,
                        ),
                        cur_dest_stride_pixels,
                        get_dbg(
                            plane_with_padding::<T>(&sc_src, plane)?,
                            (cur_width_b.get()
                                + cur_h_padding
                                + cur_v_padding * cur_sc_stride_pixels.get())..,
                        ),
                        cur_sc_stride_pixels,
                        // SAFETY: cannot be zero due to `if` check
                        unsafe { NonZeroUsize::new_unchecked(cur_width.get() - cur_width_b.get()) },
                        cur_height_b,
                    );
                }

                if height_b < height {
                    // padding of bottom non-covered region
                    vs_bitblt(
                        get_dbg_mut(
                            plane_with_padding_mut::<T>(&mut dest, plane)?,
                            (cur_height_b.get() * cur_dest_stride_pixels.get())..,
                        ),
                        cur_dest_stride_pixels,
                        get_dbg(
                            plane_with_padding::<T>(&sc_src, plane)?,
                            (cur_h_padding
                                + (cur_height_b.get() + cur_v_padding)
                                    * cur_sc_stride_pixels.get())..,
                        ),
                        cur_sc_stride_pixels,
                        cur_width,
                        // SAFETY: cannot be zero due to `if` check
                        unsafe {
                            NonZeroUsize::new_unchecked(cur_height.get() - cur_height_b.get())
                        },
                    );
                }
            }
        } else {
            if sc_behavior == SceneChangeBehavior::ReferenceFrame
                && let Ok(nref) = usize::try_from(nref)
                && nref < self.info.num_frames
            {
                src = self
                    .super_clip
                    .get_frame_filter(context, nref)
                    .expect("frame is present");
            }

            for plane in 0..num_planes {
                let dest_stride_bytes = dest.stride(plane);
                let dest_plane = plane_with_padding_mut::<T>(&mut dest, plane)?;
                let src_stride_bytes = src.stride(plane);
                let src_plane = plane_with_padding::<T>(&src, plane)?;

                let src_stride_pixels = src_stride_bytes / size_of::<T>();

                let offset = if plane == 0 {
                    h_padding + v_padding * src_stride_pixels
                } else {
                    h_padding_uv + v_padding_uv * src_stride_pixels
                };

                // SAFETY: strides cannot be zero
                unsafe {
                    vs_bitblt(
                        dest_plane,
                        NonZeroUsize::new_unchecked(dest_stride_bytes / size_of::<T>()),
                        get_dbg(src_plane, offset..),
                        NonZeroUsize::new_unchecked(src_stride_pixels),
                        if plane == 0 { width } else { width_uv },
                        if plane == 0 { height } else { height_uv },
                    );
                }
            }
        }

        Ok(dest.into())
    }

    fn plane_loop_no_overlap<T: PixelInt, const PLANE: usize>(
        &self,
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        src_plane: &MVPlane,
        src_plane_data: &[T],
        ref_plane: &MVPlane,
        ref_plane_data: &[T],
        dest_plane_data: &mut [T],
        dest_stride_bytes: NonZeroUsize,
        fake_gop: &FakeGroupOfPlanes,
        pel: Subpel,
        pel_i32: i32,
        x_ratio_uv: i32,
        y_ratio_uv: i32,
        time256: i32,
        field_shift: i32,
        th_sad: i64,
    ) {
        // SAFETY: byte strides are non-zero and divisible by pixel size.
        let dest_stride_pixels =
            unsafe { NonZeroUsize::new_unchecked(dest_stride_bytes.get() / size_of::<T>()) };

        let field_shift_uv = field_shift / y_ratio_uv;

        let mut dest_cur_offset = 0;
        for by in 0..blk_y.get() {
            let mut xx = 0;

            for bx in 0..blk_x.get() {
                let i = by * blk_x.get() + bx;
                let block = fake_gop.get_block(0, i);

                let (blx, bly, plane, plane_data) = if block.vector.sad < th_sad {
                    (
                        (block.x * pel as i32 + block.vector.x * time256 / 256)
                            / if PLANE == 0 { 1 } else { x_ratio_uv },
                        (block.y * pel as i32 + block.vector.y * time256 / 256 + field_shift)
                            / if PLANE == 0 { 1 } else { y_ratio_uv },
                        ref_plane,
                        ref_plane_data,
                    )
                } else {
                    (
                        (bx * blk_size_x.get()) as i32 * pel_i32,
                        (by * blk_size_y.get()) as i32 * pel_i32
                            + if PLANE == 0 {
                                field_shift
                            } else {
                                field_shift_uv
                            },
                        src_plane,
                        src_plane_data,
                    )
                };
                // SAFETY: SIMD variant is decided at initialization
                unsafe {
                    if PLANE == 0 {
                        (self.functions.blit)(
                            get_dbg_mut(dest_plane_data, (dest_cur_offset + xx)..)
                                .as_mut_ptr()
                                .cast(),
                            dest_stride_bytes,
                            get_dbg(plane_data, plane.get_pix_offset(blx, bly)..)
                                .as_ptr()
                                .cast(),
                            // SAFETY: size of T cannot be zero
                            plane
                                .stride
                                .saturating_mul(NonZeroUsize::new_unchecked(size_of::<T>())),
                        );
                    } else {
                        (self.functions.blit_uv)(
                            get_dbg_mut(dest_plane_data, (dest_cur_offset + xx)..)
                                .as_mut_ptr()
                                .cast(),
                            dest_stride_bytes,
                            get_dbg(plane_data, plane.get_pix_offset(blx, bly)..)
                                .as_ptr()
                                .cast(),
                            // SAFETY: size of T cannot be zero
                            plane
                                .stride
                                .saturating_mul(NonZeroUsize::new_unchecked(size_of::<T>())),
                        );
                    }
                }
                xx += blk_size_x.get();
            }
            dest_cur_offset += blk_size_y.get() * dest_stride_pixels.get();
        }
    }

    fn plane_loop_overlap<T: PixelInt, const PLANE: usize>(
        &self,
        height: NonZeroUsize,
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        overlap_x: usize,
        overlap_y: usize,
        src_plane: &MVPlane,
        src_plane_data: &[T],
        ref_plane: &MVPlane,
        ref_plane_data: &[T],
        dest_plane_data: &mut [T],
        dest_stride_bytes: NonZeroUsize,
        dest_temp_stride_bytes: NonZeroUsize,
        fake_gop: &FakeGroupOfPlanes,
        pel: Subpel,
        pel_i32: i32,
        x_ratio_uv: i32,
        y_ratio_uv: i32,
        time256: i32,
        field_shift: i32,
        th_sad: i64,
        width_b: NonZeroUsize,
        height_b: NonZeroUsize,
        bits_per_sample: NonZeroU8,
    ) {
        let mut dest_temp = vec![0u8; height.get() * dest_temp_stride_bytes.get()];
        let mut dest_temp_offset_bytes = 0;
        let field_shift_uv = field_shift / y_ratio_uv;

        let over_wins = if PLANE == 0 {
            self.over_wins.as_ref()
        } else {
            self.over_wins_uv.as_ref()
        }
        .expect("should have over_wins if overlap exists");
        for by in 0..blk_y.get() {
            let wby = ((by + blk_y.get() - 3) / (blk_y.get() - 2)) * 3;
            let mut wbx = 0;
            let mut xx = 0;

            for bx in 0..blk_x.get() {
                // select window
                // (bx + nBlkX - 3) / (nBlkX - 2);
                wbx = if bx == blk_x.get() - 1 { 2 } else { wbx };
                let win_over = over_wins.get_window(wby + wbx);
                let i = by * blk_x.get() + bx;
                let block = fake_gop.get_block(0, i);

                let (blx, bly, plane, plane_data) = if block.vector.sad < th_sad {
                    (
                        (block.x * pel as i32 + block.vector.x * time256 / 256)
                            / if PLANE == 0 { 1 } else { x_ratio_uv },
                        (block.y * pel as i32 + block.vector.y * time256 / 256 + field_shift)
                            / if PLANE == 0 { 1 } else { y_ratio_uv },
                        ref_plane,
                        ref_plane_data,
                    )
                } else {
                    (
                        (bx * (blk_size_x.get() - overlap_x)) as i32 * pel_i32,
                        (by * (blk_size_y.get() - overlap_y)) as i32 * pel_i32
                            + if PLANE == 0 {
                                field_shift
                            } else {
                                field_shift_uv
                            },
                        src_plane,
                        src_plane_data,
                    )
                };
                // SAFETY: SIMD variant is decided at initialization
                unsafe {
                    let temp_x_offset_bytes = xx * size_of::<T>() * 2;
                    if PLANE == 0 {
                        (self.functions.overlaps)(
                            get_dbg_mut(
                                &mut dest_temp,
                                (dest_temp_offset_bytes + temp_x_offset_bytes)..,
                            )
                            .as_mut_ptr(),
                            dest_temp_stride_bytes,
                            get_dbg(plane_data, plane.get_pix_offset(blx, bly)..)
                                .as_ptr()
                                .cast(),
                            // SAFETY: byte strides are non-zero and divisible by pixel size.
                            plane
                                .stride
                                .saturating_mul(NonZeroUsize::new_unchecked(size_of::<T>())),
                            win_over.as_ptr(),
                            blk_size_x,
                        );
                    } else {
                        (self.functions.overlaps_uv)(
                            get_dbg_mut(
                                &mut dest_temp,
                                (dest_temp_offset_bytes + temp_x_offset_bytes)..,
                            )
                            .as_mut_ptr(),
                            dest_temp_stride_bytes,
                            get_dbg(plane_data, plane.get_pix_offset(blx, bly)..)
                                .as_ptr()
                                .cast(),
                            // SAFETY: byte strides are non-zero and divisible by pixel size.
                            plane
                                .stride
                                .saturating_mul(NonZeroUsize::new_unchecked(size_of::<T>())),
                            win_over.as_ptr(),
                            blk_size_x,
                        );
                    }
                }
                xx += blk_size_x.get() - overlap_x;
                wbx = 1;
            }

            dest_temp_offset_bytes += dest_temp_stride_bytes.get() * (blk_size_y.get() - overlap_y);
        }

        // SAFETY: SIMD variant is decided at initialization
        unsafe {
            (self.functions.to_pixels)(
                dest_plane_data.as_mut_ptr().cast(),
                dest_stride_bytes,
                dest_temp.as_ptr(),
                dest_temp_stride_bytes,
                width_b,
                height_b,
                bits_per_sample,
            );
        }
    }

    fn select_functions(
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        chroma_blk_x: NonZeroUsize,
        chroma_blk_y: NonZeroUsize,
        bit_depth: NonZeroU8,
    ) -> CompensateFunctions {
        match bit_depth.get() {
            1..=8 => CompensateFunctions {
                overlaps: select_overlaps::<u8>(blk_size_x, blk_size_y),
                blit: select_copy::<u8>(blk_size_x, blk_size_y),
                overlaps_uv: select_overlaps::<u8>(chroma_blk_x, chroma_blk_y),
                blit_uv: select_copy::<u8>(chroma_blk_x, chroma_blk_y),
                to_pixels: select_to_pixels::<u8>(),
            },
            9..=16 => CompensateFunctions {
                overlaps: select_overlaps::<u16>(blk_size_x, blk_size_y),
                blit: select_copy::<u16>(blk_size_x, blk_size_y),
                overlaps_uv: select_overlaps::<u16>(chroma_blk_x, chroma_blk_y),
                blit_uv: select_copy::<u16>(chroma_blk_x, chroma_blk_y),
                to_pixels: select_to_pixels::<u16>(),
            },
            _ => unreachable!(),
        }
    }
}

impl<'core> Filter<'core> for Compensate<'core> {
    fn video_info(
        &self,
        _api: API,
        _core: CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        let info = self.node.info();
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> anyhow::Result<Option<FrameRef<'core>>> {
        // XXX off could be calculated during initialisation

        let nref = if self.vectors_data.delta_frame > 0 {
            let offset =
                if self.vectors_data.is_backward { 1 } else { -1 } * self.vectors_data.delta_frame;
            n as isize + offset
        } else {
            // positive frame number (special static mode)
            -self.vectors_data.delta_frame
        };

        self.vectors.request_frame_filter(context, n);

        if let Ok(nref) = usize::try_from(nref)
            && nref < n
        {
            self.super_clip.request_frame_filter(context, nref);
        }
        self.super_clip.request_frame_filter(context, n);
        if nref >= n as isize && nref < self.info.num_frames as isize {
            self.super_clip.request_frame_filter(context, nref as usize);
        }

        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> anyhow::Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Compensate: does not support clips greater than 16 bits"),
        })
    }
}
