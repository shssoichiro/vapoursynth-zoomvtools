use std::{
    num::{NonZeroU8, NonZeroUsize},
    ptr::{null, null_mut},
};

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    api::API,
    core::CoreRef,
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
    overlaps::{OverlapWindows, OverlapsFn, ToPixelsFn, select_overlaps, select_to_pixels},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MVPlaneSet, SceneChangeBehavior, Subpel},
    util::{Pixel, get_dbg, get_dbg_mut},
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
    dest_temp_pitch: NonZeroUsize,
    dest_temp_pitch_uv: NonZeroUsize,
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
        let mut scd1 = thscd1.map_or(MV_DEFAULT_SCD1 as u64, |scd| scd as u64);
        let mut scd2 = thscd2.map_or(MV_DEFAULT_SCD2 as u64, |scd| scd as u64);

        if !(0.0..=100.0).contains(&time) {
            bail!("Compensate: time must be between 0.0 and 100.0 (inclusive).");
        }

        // I like that this is called `evil`, but I don't really know a better way to handle it.
        let evil = match super_clip.get_frame(0) {
            Ok(frame) => frame,
            Err(e) => {
                bail!(
                    "Analyse: failed to retrieve first frame from super clip. Error message: {e}"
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
        let resolution = match info.resolution {
            Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            Property::Constant(res) => res,
        };
        let dest_temp_pitch = NonZeroUsize::new(
            ((vectors_data.width.get() + 15) / 16)
                * 16
                * info.format.bytes_per_sample() as usize
                * 2,
        )
        .expect("cannot be zero");
        let dest_temp_pitch_uv = NonZeroUsize::new(
            (((vectors_data.width.get() / vectors_data.x_ratio_uv.get() as usize) + 15) / 16)
                * 16
                * info.format.bytes_per_sample() as usize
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
                    vectors_data.overlap_x / vectors_data.y_ratio_uv.get() as usize,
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
            dest_temp_pitch,
            dest_temp_pitch_uv,
            super_info,
            over_wins,
            over_wins_uv,
            time256,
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
        let mut src = self
            .super_clip
            .get_frame_filter(context, n)
            .expect("frame is present");
        // SAFETY: we populate the frame contents before returning the frame
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(
                core,
                None,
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
        let dest_temp_pitch = self.dest_temp_pitch;
        let dest_temp_pitch_uv = self.dest_temp_pitch_uv;
        let super_mode_yuv = self.super_mode_yuv;
        let pel = self.vectors_data.pel;
        let h_padding = self.vectors_data.h_padding;
        let h_padding_uv = h_padding / x_ratio_uv;
        let v_padding = self.vectors_data.v_padding;
        let v_padding_uv = v_padding / y_ratio_uv;
        let sc_behavior = self.sc_behavior;
        let fields = self.fields;
        let time256 = self.time256;

        let bits_per_sample = self.super_info.format.bits_per_sample();
        let bytes_per_sample = self.super_info.format.bytes_per_sample();

        let width_b = blk_x.get() * (blk_size_x.get() - overlap_x) + overlap_x;
        let width_b_uv = width_b / x_ratio_uv;
        let height_b = blk_y.get() * (blk_size_y.get() - overlap_y) + overlap_y;
        let height_b_uv = height_b / y_ratio_uv;

        let num_planes = if super_mode_yuv.contains(MVPlaneSet::UVPLANES) {
            3
        } else {
            1
        };

        if fake_gop.is_usable(self.scd1, self.scd2) {
            // No need to check nref because nref is always in range when fgop is usable.
            let ref_ = self
                .super_clip
                .get_frame_filter(context, nref as usize)
                .expect("frame is present");
            let mut dest_p = (
                dest.plane_mut(0)?,
                if num_planes > 1 {
                    Some(dest.plane_mut(1)?)
                } else {
                    None
                },
                if num_planes > 1 {
                    Some(dest.plane_mut(2)?)
                } else {
                    None
                },
            );
            let mut dest_cur_offsets = [0; 3];
            let src_p = (
                src.plane(0)?,
                if num_planes > 1 {
                    Some(src.plane(1)?)
                } else {
                    None
                },
                if num_planes > 1 {
                    Some(src.plane(2)?)
                } else {
                    None
                },
            );
            let ref_p = (
                ref_.plane(0)?,
                if num_planes > 1 {
                    Some(ref_.plane(1)?)
                } else {
                    None
                },
                if num_planes > 1 {
                    Some(ref_.plane(2)?)
                } else {
                    None
                },
            );

            // SAFETY: strides cannot be zero
            let dest_pitches = unsafe {
                (
                    // SAFETY: stride cannot be 0
                    unsafe { NonZeroUsize::new_unchecked(dest.stride(0) / size_of::<T>()) },
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(dest.stride(1) / size_of::<T>())
                    }),
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(dest.stride(2) / size_of::<T>())
                    }),
                )
            };
            // SAFETY: strides cannot be zero
            let src_pitches = unsafe {
                (
                    // SAFETY: stride cannot be 0
                    unsafe { NonZeroUsize::new_unchecked(src.stride(0) / size_of::<T>()) },
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(src.stride(1) / size_of::<T>())
                    }),
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(src.stride(2) / size_of::<T>())
                    }),
                )
            };
            // SAFETY: strides cannot be zero
            let ref_pitches = unsafe {
                (
                    // SAFETY: stride cannot be 0
                    unsafe { NonZeroUsize::new_unchecked(ref_.stride(0) / size_of::<T>()) },
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(ref_.stride(1) / size_of::<T>())
                    }),
                    // SAFETY: stride cannot be 0
                    (num_planes > 1).then(|| unsafe {
                        NonZeroUsize::new_unchecked(ref_.stride(2) / size_of::<T>())
                    }),
                )
            };

            let ref_gof = MVGroupOfFrames::new(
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
                ref_pitches,
                self.super_clip.info().format,
            )?;
            let src_gof = MVGroupOfFrames::new(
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
                src_pitches,
                self.super_clip.info().format,
            )?;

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
                for by in 0..blk_y.get() {
                    let mut xx = [0; 3];

                    for bx in 0..blk_x.get() {
                        let i = by * blk_x.get() + bx;
                        let block = fake_gop.get_block(0, i);

                        let mut blx = [0; 3];
                        let mut bly = [0; 3];
                        let planes;
                        let planes_data;
                        if block.vector.sad < th_sad as i64 {
                            blx[0] = block.x * pel as i32 + block.vector.x * time256 / 256;
                            bly[0] =
                                block.y * pel as i32 + block.vector.y * time256 / 256 + field_shift;
                            planes = ref_planes;
                            planes_data = ref_p;
                        } else {
                            blx[0] = (bx * blk_size_x.get()) as i32 * pel as i32;
                            bly[0] = (by * blk_size_y.get()) as i32 * pel as i32 + field_shift;
                            planes = src_planes;
                            planes_data = src_p;
                        }

                        for plane in 0..num_planes {
                            // SAFETY: SIMD checks performed at fn select time
                            unsafe {
                                match plane {
                                    0 => {
                                        (self.functions.blit)(
                                            get_dbg_mut(dest_p.0, xx[0]..).as_mut_ptr(),
                                            dest_pitches.0,
                                            get_dbg(
                                                &planes_data.0,
                                                planes[0].get_pix_offset(blx[0], bly[0]),
                                            ),
                                            planes[0].pitch,
                                        );
                                        xx[0] += blk_size_y.get();
                                    }
                                    1 => {
                                        (self.functions.blit_uv)(
                                            get_dbg_mut(
                                                dest_p.1.as_mut().expect("has uv plane"),
                                                xx[1]..,
                                            )
                                            .as_mut_ptr(),
                                            dest_pitches.1.expect("has uv plane"),
                                            get_dbg(
                                                &planes_data.1.expect("has uv plane"),
                                                planes[1].get_pix_offset(blx[1], bly[1]),
                                            ),
                                            planes[1].pitch,
                                        );
                                        xx[1] += blk_size_y_uv.get();
                                    }
                                    2 => {
                                        (self.functions.blit_uv)(
                                            get_dbg_mut(
                                                dest_p.2.as_mut().expect("has uv plane"),
                                                xx[2]..,
                                            )
                                            .as_mut_ptr(),
                                            dest_pitches.2.expect("has uv plane"),
                                            get_dbg(
                                                &planes_data.2.expect("has uv plane"),
                                                planes[2].get_pix_offset(blx[2], bly[2]),
                                            ),
                                            planes[2].pitch,
                                        );
                                        xx[2] += blk_size_y_uv.get();
                                    }
                                    _ => unreachable!(),
                                }
                            }
                        }
                    }

                    for plane in 0..num_planes {
                        dest_cur_offsets[plane] = dest_cur_offsets[plane]
                            + match plane {
                                0 => blk_size_y.get() * dest_pitches.0.get(),
                                1 => {
                                    blk_size_y_uv.get()
                                        * dest_pitches.1.expect("has uv plane").get()
                                }
                                2 => {
                                    blk_size_y_uv.get()
                                        * dest_pitches.2.expect("has uv plane").get()
                                }
                                _ => unreachable!(),
                            };
                    }
                }
            } else {
                todo!("MVCompensate.c:286")
            }

            todo!("MVCompensate.c:354");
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
                todo!("MVCompensate.c:399");
            }
        }

        Ok(dest.into())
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
