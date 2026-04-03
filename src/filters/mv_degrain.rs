use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, anyhow, bail, ensure};
use itertools::Itertools;
use smallvec::SmallVec;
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
    degrain::{DegrainFn, select_degrain},
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    limit::{LimitChangesFn, select_limit_changes},
    mv_gof::MVGroupOfFrames,
    mv_plane::MVPlane,
    overlaps::{OverlapWindows, OverlapsFn, ToPixelsFn, select_overlaps, select_to_pixels},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MVPlaneSet, PlaneSelection, Subpel},
    util::{
        Pixel,
        PlaneSizeTuple,
        get_dbg,
        get_dbg_mut,
        plane_with_padding,
        plane_with_padding_mut,
        vs_bitblt,
    },
};

struct DegrainFunctions {
    overlaps: OverlapsFn,
    limit_changes: LimitChangesFn,
    overlaps_uv: OverlapsFn,
    to_pixels: ToPixelsFn,
    degrain: DegrainFn,
    degrain_uv: DegrainFn,
}

pub const MAX_RADIUS: usize = 6;
pub const MAX_REFS_SIZE: usize = 2 * MAX_RADIUS;

pub struct Degrain<'core, const RADIUS: usize> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    // TODO: use array once https://github.com/rust-lang/rust/issues/76560 is stable
    // Length is known to be `2 * RADIUS`
    vectors: SmallVec<[Node<'core>; MAX_REFS_SIZE]>,
    vectors_data: SmallVec<[MVAnalysisData; MAX_REFS_SIZE]>,
    thsad: u64,
    thsad_chroma: u64,
    scd1: u64,
    scd2: u64,
    limit: u16,
    limit_chroma: u16,
    super_clip: Node<'core>,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: Subpel,
    super_mode_yuv: MVPlaneSet,
    super_levels: usize,
    process: [bool; 3],
    over_wins: Option<OverlapWindows>,
    over_wins_uv: Option<OverlapWindows>,
    dest_temp_stride_bytes: NonZeroUsize,
    functions: DegrainFunctions,
}

impl<'core, const RADIUS: usize> Degrain<'core, RADIUS> {
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: [Node<'core>; RADIUS],
        mvfw: [Node<'core>; RADIUS],
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let thsad = thsad.unwrap_or(400) as u64;
        let thsad_chroma = thsadc.map_or(thsad, |sadc| sadc as u64);
        let plane = match plane {
            Some(plane) => PlaneSelection::try_from(plane)?,
            None => PlaneSelection::default(),
        };
        let yuv_planes = MVPlaneSet::from(plane);
        let mut scd1 = thscd1.map_or(MV_DEFAULT_SCD1, |scd| scd as u64);
        let mut scd2 = thscd2.map_or(MV_DEFAULT_SCD2, |scd| scd as u64);

        let evil = match super_clip.get_frame(0) {
            Ok(frame) => frame,
            Err(e) => {
                bail!(
                    "Degrain: failed to retrieve first frame from super clip. Error message: {e}"
                );
            }
        };
        let super_props = evil.props();
        let super_props_err = "Degrain: required properties not found in first frame of super \
                               clip. Maybe clip didn't come from mv.Super? Was the first frame \
                               trimmed away?";
        let super_props_err2 = "Degrain: parameters from super clip appear to be wrong.";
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

        let vectors: SmallVec<[Node<'_>; MAX_REFS_SIZE]> =
            mvbw.into_iter().interleave(mvfw).collect();
        let mut vectors_data: SmallVec<[MVAnalysisData; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(vectors.len());
        for vector in &vectors {
            vectors_data.push(MVAnalysisData::from_vector_clip(
                vector, "Degrain", "vectors",
            )?);
        }

        let scd1_old = scd1;
        get_dbg(&vectors_data, 0).scale_thscd(&mut scd1, &mut scd2, "Degrain")?;

        for r in 1..(RADIUS * 2) {
            let name1 = "mvbw";
            let name2 = if r == 0 {
                "mvbw".to_string()
            } else if r == 1 {
                "mvfw".to_string()
            } else if r.is_multiple_of(2) {
                format!("mvbw{}", r / 2)
            } else {
                format!("mvfw{}", r / 2)
            };
            get_dbg(&vectors_data, 0).check_similarity(
                get_dbg(&vectors_data, r),
                "Degrain",
                name1,
                &name2,
            )?;
        }

        for data in &vectors_data {
            ensure!(
                data.delta_frame > 0,
                "Degrain: cannot use motion vectors with absolute frame references."
            );
        }

        // Exclusive range is intentional to only check vectors <= `RADIUS`
        for thr in 1..RADIUS {
            // SAFETY: loop values can never be 0
            unsafe {
                Self::check_vectors(NonZeroUsize::new_unchecked(thr), &vectors_data)?;
            }
        }

        ensure!(
            get_dbg(&vectors_data, 0).is_backward,
            "Degrain: mvbw must be generated with isb=True."
        );
        ensure!(
            !get_dbg(&vectors_data, 1).is_backward,
            "Degrain: mvfw must be generated with isb=False."
        );

        // normalize to block SAD
        let thsad = thsad * scd1 / scd1_old;
        let thsad_chroma = thsad_chroma * scd1 / scd1_old;

        let node = clip;
        let info = node.info();
        let format = info.format;
        let resolution = match info.resolution {
            Property::Variable => {
                bail!("Degrain: variable resolution clips are not supported.")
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
                "Degrain: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with \
                 constant dimensions."
            );
        }

        let super_info = super_clip.info();
        let super_resolution = match super_info.resolution {
            Property::Variable => {
                bail!("Degrain: variable resolution clips are not supported.")
            }
            Property::Constant(res) => res,
        };
        let super_width = super_resolution.width;
        let vec_data_0 = get_dbg(&vectors_data, 0);
        if vec_data_0.height != super_height
            || vec_data_0.height.get() != resolution.height
            || vec_data_0.width.get() != super_width - super_hpad * 2
            || vec_data_0.width.get() != resolution.width
            || vec_data_0.pel != super_pel
        {
            bail!("Degrain: wrong source or super clip frame size");
        }

        let pixel_max = ((1u32 << info.format.bits_per_sample()) - 1) as u16;
        let limit = limit.map_or(pixel_max, |limit| limit as u16);
        let limit_chroma = limitc.map_or(limit, |limit| limit as u16);
        ensure!(
            limit <= pixel_max,
            "Degrain: limit must be between 0 and {pixel_max} (inclusive)"
        );
        ensure!(
            limit_chroma <= pixel_max,
            "Degrain: limitc must be between 0 and {pixel_max} (inclusive)"
        );

        let bytes_per_sample = format.bytes_per_sample() as usize;
        let dest_temp_stride_bytes =
            NonZeroUsize::new(((vec_data_0.width.get() + 15) / 16) * 16 * bytes_per_sample * 2)
                .expect("cannot be zero");
        let process = [
            yuv_planes.contains(MVPlaneSet::YPLANE),
            yuv_planes
                .intersection(super_mode_yuv)
                .contains(MVPlaneSet::UPLANE),
            yuv_planes
                .intersection(super_mode_yuv)
                .contains(MVPlaneSet::VPLANE),
        ];

        // SAFETY: dimensions cannot become 0 because min blk size is 4
        let blk_size_uv_x = unsafe {
            NonZeroUsize::new_unchecked(
                vec_data_0.blk_size_x.get() / vec_data_0.x_ratio_uv.get() as usize,
            )
        };
        // SAFETY: dimensions cannot become 0 because min blk size is 4
        let blk_size_uv_y = unsafe {
            NonZeroUsize::new_unchecked(
                vec_data_0.blk_size_y.get() / vec_data_0.y_ratio_uv.get() as usize,
            )
        };
        let (over_wins, over_wins_uv) = if vec_data_0.overlap_x > 0 || vec_data_0.overlap_y > 0 {
            let over_wins = Some(OverlapWindows::new(
                vec_data_0.blk_size_x,
                vec_data_0.blk_size_y,
                vec_data_0.overlap_x,
                vec_data_0.overlap_y,
            ));
            let over_wins_uv = yuv_planes
                .intersection(super_mode_yuv)
                .contains(MVPlaneSet::UVPLANES)
                .then(|| {
                    OverlapWindows::new(
                        blk_size_uv_x,
                        blk_size_uv_y,
                        vec_data_0.overlap_x / vec_data_0.x_ratio_uv.get() as usize,
                        vec_data_0.overlap_y / vec_data_0.y_ratio_uv.get() as usize,
                    )
                });
            (over_wins, over_wins_uv)
        } else {
            (None, None)
        };

        let functions = Self::select_functions(
            vec_data_0.blk_size_x,
            vec_data_0.blk_size_y,
            blk_size_uv_x,
            blk_size_uv_y,
            vec_data_0.bits_per_sample,
        );

        Ok(Self {
            node,
            info,
            vectors,
            vectors_data,
            thsad,
            thsad_chroma,
            scd1,
            scd2,
            limit,
            limit_chroma,
            super_clip,
            super_hpad,
            super_vpad,
            super_pel,
            super_mode_yuv,
            super_levels,
            process,
            over_wins,
            over_wins_uv,
            dest_temp_stride_bytes,
            functions,
        })
    }

    #[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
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

        // SAFETY: cannot be zero
        let bits_per_sample =
            unsafe { NonZeroU8::new_unchecked(self.info.format.bits_per_sample()) };

        let has_chroma = self.info.format.plane_count() > 1;

        // SAFETY: strides cannot be zero
        let dest_strides_bytes = unsafe {
            (
                NonZeroUsize::new_unchecked(dest.stride(0)),
                has_chroma.then(|| NonZeroUsize::new_unchecked(dest.stride(1))),
                has_chroma.then(|| NonZeroUsize::new_unchecked(dest.stride(2))),
            )
        };
        // SAFETY: strides cannot be zero
        let src_strides_bytes = unsafe {
            (
                NonZeroUsize::new_unchecked(src.stride(0)),
                has_chroma.then(|| NonZeroUsize::new_unchecked(src.stride(1))),
                has_chroma.then(|| NonZeroUsize::new_unchecked(src.stride(2))),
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

        let mut is_usable: SmallVec<[bool; MAX_REFS_SIZE]> = SmallVec::with_capacity(RADIUS * 2);
        let mut fake_gops: SmallVec<[FakeGroupOfPlanes; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        let mut ref_strides_bytes: SmallVec<[Option<PlaneSizeTuple>; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        let mut ref_strides_pixels: SmallVec<[Option<PlaneSizeTuple>; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        let mut ref_frames: SmallVec<[Option<FrameRef<'_>>; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);

        for r in 0..(RADIUS * 2) {
            let frame = get_dbg(&self.vectors, r)
                .get_frame_filter(context, n)
                .expect("frame should exist");
            let vector_data = get_dbg(&self.vectors_data, r);
            let mut fake_gop = FakeGroupOfPlanes::new(vector_data);
            let mvprops = frame.props();
            fake_gop.update(mvprops.get_data(PROP_VECTORS)?)?;
            let cur_is_usable = fake_gop.is_usable(self.scd1, self.scd2);

            if cur_is_usable {
                let offset = vector_data.delta_frame * if vector_data.is_backward { 1 } else { -1 };
                let ref_frame = self
                    .super_clip
                    .get_frame_filter(context, (n as isize + offset) as usize)
                    .expect("frame should exist");
                // SAFETY: strides cannot be zero
                let stride_bytes = unsafe {
                    (
                        NonZeroUsize::new_unchecked(ref_frame.stride(0)),
                        has_chroma.then(|| NonZeroUsize::new_unchecked(ref_frame.stride(1))),
                        has_chroma.then(|| NonZeroUsize::new_unchecked(ref_frame.stride(2))),
                    )
                };
                // SAFETY: byte strides are non-zero and divisible by pixel size.
                let stride_pixels = unsafe {
                    (
                        NonZeroUsize::new_unchecked(stride_bytes.0.get() / size_of::<T>()),
                        stride_bytes.1.map(|stride| {
                            NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())
                        }),
                        stride_bytes.2.map(|stride| {
                            NonZeroUsize::new_unchecked(stride.get() / size_of::<T>())
                        }),
                    )
                };
                ref_strides_bytes.push(Some(stride_bytes));
                ref_strides_pixels.push(Some(stride_pixels));
                ref_frames.push(Some(ref_frame));
            } else {
                ref_strides_bytes.push(None);
                ref_strides_pixels.push(None);
                ref_frames.push(None);
            }
            is_usable.push(cur_is_usable);
            fake_gops.push(fake_gop);
        }

        let first_vectors_data = get_dbg(&self.vectors_data, 0);
        let x_ratio_uv = first_vectors_data.x_ratio_uv;
        let y_ratio_uv = first_vectors_data.y_ratio_uv;
        let x_ratio_uv_usize = first_vectors_data.x_ratio_uv.get() as usize;
        let y_ratio_uv_usize = first_vectors_data.y_ratio_uv.get() as usize;
        let blk_x = first_vectors_data.blk_x;
        let blk_y = first_vectors_data.blk_y;
        let width = first_vectors_data.width;
        // SAFETY: chroma size can't be 0
        let width_uv = unsafe { NonZeroUsize::new_unchecked(width.get() / x_ratio_uv_usize) };
        let height = first_vectors_data.height;
        // SAFETY: chroma size can't be 0
        let height_uv = unsafe { NonZeroUsize::new_unchecked(height.get() / y_ratio_uv_usize) };
        let overlap_x = first_vectors_data.overlap_x;
        let overlap_x_uv = overlap_x / x_ratio_uv_usize;
        let overlap_y = first_vectors_data.overlap_y;
        let overlap_y_uv = overlap_y / y_ratio_uv_usize;
        let blk_size_x = first_vectors_data.blk_size_x;
        // SAFETY: block size can't be 0
        let blk_size_x_uv =
            unsafe { NonZeroUsize::new_unchecked(blk_size_x.get() / x_ratio_uv_usize) };
        let blk_size_y = first_vectors_data.blk_size_y;
        // SAFETY: block size can't be 0
        let blk_size_y_uv =
            unsafe { NonZeroUsize::new_unchecked(blk_size_y.get() / y_ratio_uv_usize) };
        // SAFETY: cannot be zero
        let width_b = unsafe {
            NonZeroUsize::new_unchecked(blk_x.get() * (blk_size_x.get() - overlap_x) + overlap_x)
        };
        // SAFETY: cannot be zero
        let width_b_uv = unsafe { NonZeroUsize::new_unchecked(width_b.get() / x_ratio_uv_usize) };
        // SAFETY: cannot be zero
        let height_b = unsafe {
            NonZeroUsize::new_unchecked(blk_y.get() * (blk_size_y.get() - overlap_y) + overlap_y)
        };
        // SAFETY: cannot be zero
        let height_b_uv = unsafe { NonZeroUsize::new_unchecked(height_b.get() / y_ratio_uv_usize) };
        let th_sad = self.thsad;
        let th_sad_chroma = self.thsad_chroma;
        let limit = self.limit;
        let limit_chroma = self.limit_chroma;
        let log_pel = first_vectors_data.pel.log();

        let mut ref_gof: SmallVec<[MVGroupOfFrames; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        for _r in 0..(RADIUS * 2) {
            ref_gof.push(MVGroupOfFrames::new(
                self.super_levels,
                width,
                height,
                self.super_pel,
                self.super_hpad,
                self.super_vpad,
                self.super_mode_yuv,
                x_ratio_uv,
                y_ratio_uv,
                bits_per_sample,
                get_dbg(&ref_strides_pixels, 0).unwrap_or(src_strides_pixels),
                self.info.format,
            )?);
        }

        let mut planes: SmallVec<[Option<&[MVPlane]>; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        for r in 0..(RADIUS * 2) {
            if *get_dbg(&is_usable, r) {
                get_dbg_mut(&mut ref_gof, r)
                    .update(get_dbg(&ref_strides_pixels, r).expect("ref is usable"));
            }
        }
        for r in 0..(RADIUS * 2) {
            if *get_dbg(&is_usable, r) {
                // We do this in a separate loop from above to avoid cloning
                planes.push(Some(&get_dbg(&get_dbg(&ref_gof, r).frames, 0).planes));
            } else {
                planes.push(None);
            }
        }

        let ref_planes = ref_frames
            .iter()
            .map(|r| {
                r.as_ref().map(|r| {
                    (
                        plane_with_padding(r, 0).expect("has luma plane"),
                        has_chroma.then(|| plane_with_padding(r, 1).expect("has chroma")),
                        has_chroma.then(|| plane_with_padding(r, 2).expect("has chroma")),
                    )
                })
            })
            .collect::<Box<[_]>>();
        let pixel_max = ((1u32 << bits_per_sample.get()) - 1) as u16;
        for plane in 0..self.info.format.plane_count() {
            let dest_plane = plane_with_padding_mut::<T>(&mut dest, plane)?;
            let src_plane = plane_with_padding(&src, plane)?;
            if !get_dbg(&self.process, plane) {
                dest_plane.copy_from_slice(src_plane);
                continue;
            }

            if overlap_x == 0 && overlap_y == 0 {
                match plane {
                    0 => {
                        let ref_planes: Box<[_]> =
                            ref_planes.iter().map(|r| r.map(|r| r.0)).collect();
                        self.plane_loop_no_overlap::<T, 0>(
                            blk_size_x,
                            blk_size_y,
                            blk_x,
                            blk_y,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.0,
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad,
                            width,
                            width_b,
                            height,
                            height_b,
                            dest_plane,
                            dest_strides_pixels.0,
                            src_plane,
                            &ref_planes,
                        );
                    }
                    1 => {
                        let ref_planes: Box<[_]> = ref_planes
                            .iter()
                            .map(|r| r.map(|r| r.1.expect("has chroma")))
                            .collect();
                        self.plane_loop_no_overlap::<T, 1>(
                            blk_size_x_uv,
                            blk_size_y_uv,
                            blk_x,
                            blk_y,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.1.expect("has chroma"),
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad_chroma,
                            width_uv,
                            width_b_uv,
                            height_uv,
                            height_b_uv,
                            dest_plane,
                            dest_strides_pixels.1.expect("has chroma"),
                            src_plane,
                            &ref_planes,
                        );
                    }
                    2 => {
                        let ref_planes: Box<[_]> = ref_planes
                            .iter()
                            .map(|r| r.map(|r| r.2.expect("has chroma")))
                            .collect();
                        self.plane_loop_no_overlap::<T, 2>(
                            blk_size_x_uv,
                            blk_size_y_uv,
                            blk_x,
                            blk_y,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.2.expect("has chroma"),
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad_chroma,
                            width_uv,
                            width_b_uv,
                            height_uv,
                            height_b_uv,
                            dest_plane,
                            dest_strides_pixels.2.expect("has chroma"),
                            src_plane,
                            &ref_planes,
                        );
                    }
                    _ => unreachable!(),
                }
            } else {
                match plane {
                    0 => {
                        let ref_planes: Box<[_]> =
                            ref_planes.iter().map(|r| r.map(|r| r.0)).collect();
                        self.plane_loop_overlap::<T, 0>(
                            blk_size_x,
                            blk_size_y,
                            blk_x,
                            blk_y,
                            overlap_x,
                            overlap_y,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.0,
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad,
                            width,
                            width_b,
                            height,
                            height_b,
                            dest_plane,
                            dest_strides_pixels.0,
                            src_plane,
                            &ref_planes,
                            self.over_wins.as_ref().expect("has luma"),
                            bits_per_sample,
                        );
                    }
                    1 => {
                        let ref_planes: Box<[_]> = ref_planes
                            .iter()
                            .map(|r| r.map(|r| r.1.expect("has chroma")))
                            .collect();
                        self.plane_loop_overlap::<T, 1>(
                            blk_size_x_uv,
                            blk_size_y_uv,
                            blk_x,
                            blk_y,
                            overlap_x_uv,
                            overlap_y_uv,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.1.expect("has chroma"),
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad_chroma,
                            width_uv,
                            width_b_uv,
                            height_uv,
                            height_b_uv,
                            dest_plane,
                            dest_strides_pixels.1.expect("has chroma"),
                            src_plane,
                            &ref_planes,
                            self.over_wins_uv.as_ref().expect("has chroma"),
                            bits_per_sample,
                        );
                    }
                    2 => {
                        let ref_planes: Box<[_]> = ref_planes
                            .iter()
                            .map(|r| r.map(|r| r.2.expect("has chroma")))
                            .collect();
                        self.plane_loop_overlap::<T, 2>(
                            blk_size_x_uv,
                            blk_size_y_uv,
                            blk_x,
                            blk_y,
                            overlap_x_uv,
                            overlap_y_uv,
                            &is_usable,
                            &fake_gops,
                            &planes,
                            src_strides_pixels.2.expect("has chroma"),
                            log_pel,
                            x_ratio_uv,
                            y_ratio_uv,
                            th_sad_chroma,
                            width_uv,
                            width_b_uv,
                            height_uv,
                            height_b_uv,
                            dest_plane,
                            dest_strides_pixels.2.expect("has chroma"),
                            src_plane,
                            &ref_planes,
                            self.over_wins_uv.as_ref().expect("has chroma"),
                            bits_per_sample,
                        );
                    }
                    _ => unreachable!(),
                }
            }

            match plane {
                0 => {
                    if limit < pixel_max {
                        // SAFETY: SIMD version is chosen at initialization
                        unsafe {
                            (self.functions.limit_changes)(
                                dest_plane.as_mut_ptr().cast(),
                                dest_strides_bytes.0,
                                src_plane.as_ptr().cast(),
                                src_strides_bytes.0,
                                width,
                                height,
                                limit,
                            );
                        }
                    }
                }
                1 => {
                    if limit_chroma < pixel_max {
                        // SAFETY: SIMD version is chosen at initialization
                        unsafe {
                            (self.functions.limit_changes)(
                                dest_plane.as_mut_ptr().cast(),
                                dest_strides_bytes.1.expect("has chroma"),
                                src_plane.as_ptr().cast(),
                                src_strides_bytes.1.expect("has chroma"),
                                width_uv,
                                height_uv,
                                limit_chroma,
                            );
                        }
                    }
                }
                2 => {
                    if limit_chroma < pixel_max {
                        // SAFETY: SIMD version is chosen at initialization
                        unsafe {
                            (self.functions.limit_changes)(
                                dest_plane.as_mut_ptr().cast(),
                                dest_strides_bytes.2.expect("has chroma"),
                                src_plane.as_ptr().cast(),
                                src_strides_bytes.2.expect("has chroma"),
                                width_uv,
                                height_uv,
                                limit_chroma,
                            );
                        }
                    }
                }
                _ => unreachable!(),
            }
        }

        Ok(dest.into())
    }

    fn check_vectors(thr: NonZeroUsize, vectors_data: &[MVAnalysisData]) -> Result<()> {
        let thr = thr.get();
        if thr >= RADIUS {
            return Ok(());
        }

        let backward_n = get_dbg(vectors_data, thr * 2);
        let forward_n = get_dbg(vectors_data, thr * 2 + 1);
        let backward_p = get_dbg(vectors_data, (thr - 1) * 2);
        let forward_p = get_dbg(vectors_data, (thr - 1) * 2 + 1);

        ensure!(
            backward_n.is_backward,
            "Degrain: mvbw must be generated with isb=True."
        );
        ensure!(
            !forward_n.is_backward,
            "Degrain: mvfw must be generated with isb=False."
        );
        ensure!(
            backward_n.delta_frame > backward_p.delta_frame,
            "Degrain: mvbwN must have greater delta than mvbwP."
        );
        ensure!(
            forward_n.delta_frame > forward_p.delta_frame,
            "Degrain: mvfwN must have greater delta than mvfwP."
        );

        Ok(())
    }

    fn select_functions(
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        chroma_blk_x: NonZeroUsize,
        chroma_blk_y: NonZeroUsize,
        bit_depth: NonZeroU8,
    ) -> DegrainFunctions {
        match bit_depth.get() {
            1..=8 => DegrainFunctions {
                overlaps: select_overlaps::<u8>(blk_size_x, blk_size_y),
                overlaps_uv: select_overlaps::<u8>(chroma_blk_x, chroma_blk_y),
                to_pixels: select_to_pixels::<u8>(),
                limit_changes: select_limit_changes::<u8>(),
                degrain: select_degrain::<u8, RADIUS>(blk_size_x, blk_size_y),
                degrain_uv: select_degrain::<u8, RADIUS>(chroma_blk_x, chroma_blk_y),
            },
            9..=16 => DegrainFunctions {
                overlaps: select_overlaps::<u16>(blk_size_x, blk_size_y),
                overlaps_uv: select_overlaps::<u16>(chroma_blk_x, chroma_blk_y),
                to_pixels: select_to_pixels::<u16>(),
                limit_changes: select_limit_changes::<u16>(),
                degrain: select_degrain::<u16, RADIUS>(blk_size_x, blk_size_y),
                degrain_uv: select_degrain::<u16, RADIUS>(chroma_blk_x, chroma_blk_y),
            },
            _ => unreachable!(),
        }
    }

    fn plane_loop_no_overlap<T: Pixel, const PLANE: usize>(
        &self,
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        is_usable: &[bool],
        fake_gops: &[FakeGroupOfPlanes],
        mv_planes: &[Option<&[MVPlane]>],
        src_stride_pixels: NonZeroUsize,
        log_pel: usize,
        x_sub_uv: NonZeroU8,
        y_sub_uv: NonZeroU8,
        th_sad: u64,
        width: NonZeroUsize,
        width_b: NonZeroUsize,
        height: NonZeroUsize,
        height_b: NonZeroUsize,
        dest_plane: &mut [T],
        dest_stride_pixels: NonZeroUsize,
        src_plane: &[T],
        ref_planes: &[Option<&[T]>],
    ) {
        // SAFETY: size_of T cannot be 0
        let src_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(src_stride_pixels.get() * size_of::<T>()) };
        // SAFETY: size_of T cannot be 0
        let dest_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(dest_stride_pixels.get() * size_of::<T>()) };

        let blk_y = blk_y.get();
        let blk_x = blk_x.get();
        let mut src_current_offset = 0;
        let mut dest_current_offset = 0;

        for by in 0..blk_y {
            let mut xx = 0;
            for bx in 0..blk_x {
                let i = by * blk_x + bx;

                let mut strides: SmallVec<[NonZeroUsize; MAX_REFS_SIZE]> =
                    SmallVec::with_capacity(RADIUS * 2);
                let mut w_src = 0;
                let mut w_refs: SmallVec<[i32; MAX_REFS_SIZE]> =
                    SmallVec::with_capacity(RADIUS * 2);
                let mut refs: SmallVec<[&[T]; MAX_REFS_SIZE]> = SmallVec::with_capacity(RADIUS * 2);

                for r in 0..(RADIUS * 2) {
                    self.use_block::<T, PLANE>(
                        &mut refs,
                        &mut strides,
                        &mut w_refs,
                        *get_dbg(is_usable, r),
                        get_dbg(fake_gops, r),
                        i,
                        get_dbg(mv_planes, r).map(|p| get_dbg(p, PLANE)),
                        src_current_offset,
                        xx,
                        src_stride_bytes,
                        log_pel,
                        x_sub_uv,
                        y_sub_uv,
                        th_sad,
                        *get_dbg(ref_planes, r),
                        src_plane,
                    );
                }

                normalize_weights::<RADIUS>(&mut w_src, &mut w_refs);

                let refs = refs
                    .into_iter()
                    .map(|r| r.as_ptr().cast())
                    .collect::<Box<[_]>>();
                // SAFETY: SIMD version is chosen at initialization
                unsafe {
                    if PLANE == 0 {
                        (self.functions.degrain)(
                            dest_plane.as_mut_ptr().add(dest_current_offset + xx).cast(),
                            dest_stride_bytes,
                            src_plane.as_ptr().add(src_current_offset + xx).cast(),
                            src_stride_bytes,
                            &refs,
                            &strides,
                            w_src,
                            &w_refs,
                        );
                    } else {
                        (self.functions.degrain_uv)(
                            dest_plane.as_mut_ptr().add(dest_current_offset + xx).cast(),
                            dest_stride_bytes,
                            src_plane.as_ptr().add(src_current_offset + xx).cast(),
                            src_stride_bytes,
                            &refs,
                            &strides,
                            w_src,
                            &w_refs,
                        );
                    }
                }
                xx += blk_size_x.get();

                if bx == blk_x - 1 && width > width_b {
                    // right non-covered region
                    vs_bitblt(
                        get_dbg_mut(dest_plane, (dest_current_offset + width_b.get())..),
                        dest_stride_pixels,
                        get_dbg(src_plane, (src_current_offset + width_b.get())..),
                        src_stride_pixels,
                        // SAFETY: `if` guarantees `width` is larger than `width_b`
                        unsafe { NonZeroUsize::new_unchecked(width.get() - width_b.get()) },
                        blk_size_y,
                    );
                }
            }

            dest_current_offset += blk_size_y.get() * dest_stride_pixels.get();
            src_current_offset += blk_size_y.get() * src_stride_pixels.get();

            if by == blk_y - 1 && height > height_b {
                // bottom uncovered region
                vs_bitblt(
                    get_dbg_mut(dest_plane, dest_current_offset..),
                    dest_stride_pixels,
                    get_dbg(src_plane, src_current_offset..),
                    src_stride_pixels,
                    width,
                    // SAFETY: `if` guarantees `height` is larger than `height_b`
                    unsafe { NonZeroUsize::new_unchecked(height.get() - height_b.get()) },
                );
            }
        }
    }

    fn plane_loop_overlap<T: Pixel, const PLANE: usize>(
        &self,
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        overlap_x: usize,
        overlap_y: usize,
        is_usable: &[bool],
        fake_gops: &[FakeGroupOfPlanes],
        mv_planes: &[Option<&[MVPlane]>],
        src_stride_pixels: NonZeroUsize,
        log_pel: usize,
        x_sub_uv: NonZeroU8,
        y_sub_uv: NonZeroU8,
        th_sad: u64,
        width: NonZeroUsize,
        width_b: NonZeroUsize,
        height: NonZeroUsize,
        height_b: NonZeroUsize,
        dest_plane: &mut [T],
        dest_stride_pixels: NonZeroUsize,
        src_plane: &[T],
        ref_planes: &[Option<&[T]>],
        over_wins: &OverlapWindows,
        bits_per_sample: NonZeroU8,
    ) {
        // SAFETY: size_of T cannot be 0
        let src_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(src_stride_pixels.get() * size_of::<T>()) };
        // SAFETY: size_of T cannot be 0
        let dest_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(dest_stride_pixels.get() * size_of::<T>()) };
        // SAFETY: size of T cannot be zero
        let temp_block_stride_bytes =
            blk_size_x.saturating_mul(unsafe { NonZeroUsize::new_unchecked(size_of::<T>()) });

        let blk_y = blk_y.get();
        let blk_x = blk_x.get();
        let mut src_current_offset = 0;
        let mut dest_temp_current_offset = 0;

        let mut temp_block = vec![0u8; temp_block_stride_bytes.get() * height.get()];
        let mut dest_temp = vec![0u8; self.dest_temp_stride_bytes.get() * height_b.get()];

        for by in 0..blk_y {
            let wby = ((by + blk_y - 3) / (blk_y - 2)) * 3;
            let mut wbx = 0;
            let mut xx = 0;
            for bx in 0..blk_x {
                wbx = if bx == blk_x - 1 { 2 } else { wbx };
                let win_over = over_wins.get_window(wby + wbx);
                let i = by * blk_x + bx;

                let mut strides: SmallVec<[NonZeroUsize; MAX_REFS_SIZE]> =
                    SmallVec::with_capacity(RADIUS * 2);
                let mut w_src = 0;
                let mut w_refs: SmallVec<[i32; MAX_REFS_SIZE]> =
                    SmallVec::with_capacity(RADIUS * 2);
                let mut refs: SmallVec<[&[T]; MAX_REFS_SIZE]> = SmallVec::with_capacity(RADIUS * 2);

                for r in 0..(RADIUS * 2) {
                    self.use_block::<T, PLANE>(
                        &mut refs,
                        &mut strides,
                        &mut w_refs,
                        *get_dbg(is_usable, r),
                        get_dbg(fake_gops, r),
                        i,
                        get_dbg(mv_planes, r).map(|p| get_dbg(p, PLANE)),
                        src_current_offset,
                        xx,
                        src_stride_bytes,
                        log_pel,
                        x_sub_uv,
                        y_sub_uv,
                        th_sad,
                        *get_dbg(ref_planes, r),
                        src_plane,
                    );
                }

                normalize_weights::<RADIUS>(&mut w_src, &mut w_refs);
                let refs = refs
                    .into_iter()
                    .map(|r| r.as_ptr().cast())
                    .collect::<Box<[_]>>();

                if PLANE == 0 {
                    // SAFETY: SIMD version is chosen at initialization
                    unsafe {
                        (self.functions.degrain)(
                            temp_block.as_mut_ptr().cast(),
                            temp_block_stride_bytes,
                            src_plane.as_ptr().add(src_current_offset + xx).cast(),
                            src_stride_bytes,
                            &refs,
                            &strides,
                            w_src,
                            &w_refs,
                        );
                        let temp_x_offset_bytes = xx * size_of::<T>() * 2;
                        (self.functions.overlaps)(
                            dest_temp
                                .as_mut_ptr()
                                .add(dest_temp_current_offset + temp_x_offset_bytes)
                                .cast(),
                            self.dest_temp_stride_bytes,
                            temp_block.as_ptr().cast(),
                            temp_block_stride_bytes,
                            win_over.as_ptr(),
                            blk_size_x,
                        );
                    }
                } else {
                    // SAFETY: SIMD version is chosen at initialization
                    unsafe {
                        (self.functions.degrain_uv)(
                            temp_block.as_mut_ptr().cast(),
                            temp_block_stride_bytes,
                            src_plane.as_ptr().add(src_current_offset + xx).cast(),
                            src_stride_bytes,
                            &refs,
                            &strides,
                            w_src,
                            &w_refs,
                        );
                        let temp_x_offset_bytes = xx * size_of::<T>() * 2;
                        (self.functions.overlaps_uv)(
                            dest_temp
                                .as_mut_ptr()
                                .add(dest_temp_current_offset + temp_x_offset_bytes)
                                .cast(),
                            self.dest_temp_stride_bytes,
                            temp_block.as_ptr().cast(),
                            temp_block_stride_bytes,
                            win_over.as_ptr(),
                            blk_size_x,
                        );
                    }
                }

                xx += blk_size_x.get() - overlap_x;
                wbx = 1;
            }

            src_current_offset += (blk_size_y.get() - overlap_y) * src_stride_pixels.get();
            dest_temp_current_offset +=
                (blk_size_y.get() - overlap_y) * self.dest_temp_stride_bytes.get();
        }

        // SAFETY: SIMD version is chosen at initialization
        unsafe {
            (self.functions.to_pixels)(
                dest_plane.as_mut_ptr().cast(),
                dest_stride_bytes,
                dest_temp.as_ptr(),
                self.dest_temp_stride_bytes,
                width_b,
                height_b,
                bits_per_sample,
            );
        }

        if width > width_b {
            // right non-covered region
            vs_bitblt(
                get_dbg_mut(dest_plane, width_b.get()..),
                dest_stride_pixels,
                get_dbg(src_plane, width_b.get()..),
                src_stride_pixels,
                // SAFETY: `if` guarantees `width` is larger than `width_b`
                unsafe { NonZeroUsize::new_unchecked(width.get() - width_b.get()) },
                height_b,
            );
        }

        if height > height_b {
            // bottom uncovered region
            vs_bitblt(
                get_dbg_mut(dest_plane, (dest_stride_pixels.get() * height_b.get())..),
                dest_stride_pixels,
                get_dbg(src_plane, (src_stride_pixels.get() * height_b.get())..),
                src_stride_pixels,
                width,
                // SAFETY: `if` guarantees `height` is larger than `height_b`
                unsafe { NonZeroUsize::new_unchecked(height.get() - height_b.get()) },
            );
        }
    }

    fn use_block<'a, T: Pixel, const PLANE: usize>(
        &self,
        refs: &mut SmallVec<[&'a [T]; MAX_REFS_SIZE]>,
        strides: &mut SmallVec<[NonZeroUsize; MAX_REFS_SIZE]>,
        w_refs: &mut SmallVec<[i32; MAX_REFS_SIZE]>,
        is_usable: bool,
        fake_gop: &FakeGroupOfPlanes,
        i: usize,
        mv_plane: Option<&MVPlane>,
        src_offset: usize,
        xx: usize,
        src_stride_bytes: NonZeroUsize,
        log_pel: usize,
        x_sub_uv: NonZeroU8,
        y_sub_uv: NonZeroU8,
        th_sad: u64,
        ref_plane: Option<&'a [T]>,
        src_plane: &'a [T],
    ) {
        if is_usable {
            let mv_plane = mv_plane.expect("ref is usable");
            let block = fake_gop.get_block(0, i);
            let blx = (block.x << log_pel) + block.vector.x;
            let bly = (block.y << log_pel) + block.vector.y;
            let offset = mv_plane.get_pix_offset(
                if PLANE == 0 {
                    blx
                } else {
                    blx / x_sub_uv.get() as i32
                },
                if PLANE == 0 {
                    bly
                } else {
                    bly / y_sub_uv.get() as i32
                },
            );
            // SAFETY: size_of::<T>() is non-zero and stride is non-zero.
            let ref_stride_bytes =
                unsafe { NonZeroUsize::new_unchecked(mv_plane.stride.get() * size_of::<T>()) };
            strides.push(ref_stride_bytes);
            refs.push(get_dbg(ref_plane.expect("ref is usable"), offset..));
            let block_sad = block.vector.sad;
            w_refs.push(degrain_weight(th_sad as i64, block_sad));
        } else {
            refs.push(get_dbg(src_plane, (src_offset + xx)..));
            strides.push(src_stride_bytes);
            w_refs.push(0);
        }
    }
}

fn degrain_weight(th_sad: i64, block_sad: i64) -> i32 {
    if block_sad > th_sad {
        return 0;
    }

    (((th_sad - block_sad) * (th_sad + block_sad) * 256) as f64
        / (th_sad * th_sad + block_sad * block_sad) as f64) as i32
}

fn normalize_weights<const RADIUS: usize>(w_src: &mut i32, w_refs: &mut [i32]) {
    // normalise weights to 256
    *w_src = 256;
    let mut w_sum = *w_src + 1;
    for r in 0..(RADIUS * 2) {
        let w_ref = get_dbg(w_refs, r);
        w_sum += *w_ref;
    }

    let scale = 256.0 / w_sum as f64;

    for r in 0..(RADIUS * 2) {
        let w_ref = get_dbg_mut(w_refs, r);
        *w_ref = (*w_ref as f64 * scale) as _;
        *w_src -= *w_ref;
    }
}

impl<'core, const RADIUS: usize> Filter<'core> for Degrain<'core, RADIUS> {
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
        for r in (0..(RADIUS * 2)).step_by(2) {
            // Backward
            get_dbg(&self.vectors, r).request_frame_filter(context, n);
            // Forward
            get_dbg(&self.vectors, r + 1).request_frame_filter(context, n);

            let n = n as isize;
            // Backward
            let off_b = get_dbg(&self.vectors_data, r).delta_frame;
            if n + off_b < self.info.num_frames as isize {
                self.super_clip
                    .request_frame_filter(context, (n + off_b) as usize);
            }

            // Forward
            let off_f = -get_dbg(&self.vectors_data, r + 1).delta_frame;
            if n + off_f >= 0 {
                self.super_clip
                    .request_frame_filter(context, (n + off_f) as usize);
            }
        }

        self.node.request_frame_filter(context, n);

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
            _ => bail!("Degrain: does not support clips greater than 16 bits"),
        })
    }
}
