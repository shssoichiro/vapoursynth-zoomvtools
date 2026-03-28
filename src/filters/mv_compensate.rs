use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    api::API,
    core::CoreRef,
    frame::FrameRef,
    node::Node,
    plugins::{Filter, FrameContext},
    video_info::VideoInfo,
};

use crate::{
    copy::{CopyFn, select_copy},
    filters::MVAnalysisData,
    overlaps::{OverlapWindows, OverlapsFn, select_overlaps},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MVPlaneSet, SceneChangeBehavior, Subpel},
    util::Pixel,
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
            vapoursynth::prelude::Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            vapoursynth::prelude::Property::Constant(res) => res,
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
            vapoursynth::prelude::Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            vapoursynth::prelude::Property::Constant(res) => res,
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
        todo!()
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
            },
            9..=16 => CompensateFunctions {
                overlaps: select_overlaps::<u16>(blk_size_x, blk_size_y),
                blit: select_copy::<u16>(blk_size_x, blk_size_y),
                overlaps_uv: select_overlaps::<u16>(chroma_blk_x, chroma_blk_y),
                blit_uv: select_copy::<u16>(chroma_blk_x, chroma_blk_y),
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
