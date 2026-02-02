use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    core::CoreRef,
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, FrameRef},
    video_info::VideoInfo,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::mv_analyse::MVAnalysisData,
    group_of_planes::GroupOfPlanes,
    params::{DctMode, DivideMode, MVPlaneSet, MotionFlags, SearchType, Subpel},
    util::{Pixel, plane_with_padding},
};

#[derive(Debug)]
pub struct Recalculate<'core> {
    /// Input clip
    node: Node<'core>,
    info: VideoInfo<'core>,
    th_sad: u64,
    smooth: bool,
    search_type: SearchType,
    search_param: i32,
    chroma: bool,
    truemotion: bool,
    lambda: u32,
    penalty_new: u16,
    dct_mode: DctMode,
    divide_extra: DivideMode,
    meander: bool,
    fields: bool,
    tff: Option<bool>,
    mode_yuv: MVPlaneSet,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: Subpel,
    super_mode_yuv: MVPlaneSet,
    super_levels: usize,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    analysis_data: MVAnalysisData,
    analysis_data_divided: Option<MVAnalysisData>,
}

impl<'core> Recalculate<'core> {
    pub fn new(
        super_: Node<'core>,
        vectors: Node<'core>,
        thsad: Option<i64>,
        smooth: Option<i64>,
        blksize: Option<i64>,
        blksizev: Option<i64>,
        search: Option<i64>,
        searchparam: Option<i64>,
        lambda: Option<i64>,
        chroma: Option<i64>,
        truemotion: Option<i64>,
        pnew: Option<i64>,
        overlap: Option<i64>,
        overlapv: Option<i64>,
        divide: Option<i64>,
        meander: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
        dct: Option<i64>,
    ) -> Result<Self> {
        let th_sad = thsad.map_or(Ok(200), u64::try_from)?;
        let smooth = smooth.is_none_or(|smooth| smooth > 0);
        let blk_size_x = blksize.map_or(Ok(8), usize::try_from)?;
        let blk_size_y = blksizev.map_or(Ok(blk_size_x), usize::try_from)?;
        let search_type = search.map_or(Ok(SearchType::Hex2), SearchType::try_from)?;
        let mut search_param = searchparam.map_or(Ok(2), i32::try_from)?;
        let chroma = chroma.is_none_or(|chroma| chroma > 0);
        let truemotion = truemotion.is_none_or(|truemotion| truemotion > 0);
        let lambda = lambda.map_or(
            Ok(if truemotion {
                (1000 * blk_size_x * blk_size_y / 64) as u32
            } else {
                0
            }),
            u32::try_from,
        )?;
        let penalty_new = pnew.map_or(Ok(if truemotion { 50 } else { 0 }), u16::try_from)?;
        let overlap_x = overlap.map_or(Ok(0), usize::try_from)?;
        let overlap_y = overlapv.map_or(Ok(overlap_x), usize::try_from)?;
        let dct_mode = dct.map_or(Ok(DctMode::Spatial), DctMode::try_from)?;
        let divide_extra = divide.map_or(Ok(DivideMode::None), DivideMode::try_from)?;
        let meander = meander.is_none_or(|meander| meander > 0);
        let fields = fields.is_some_and(|fields| fields > 0);
        let tff = tff.map(|tff| tff > 0);

        if dct_mode as u8 >= 5 && blk_size_x == 16 && blk_size_y == 2 {
            bail!("Recalculate: dct 5..10 cannot work with 16x2 blocks.");
        }
        match (blk_size_x, blk_size_y) {
            // Allowed block sizes
            (4, 4)
            | (8, 4)
            | (8, 8)
            | (16, 2)
            | (16, 8)
            | (16, 16)
            | (32, 16)
            | (32, 32)
            | (64, 32)
            | (64, 64)
            | (128, 64)
            | (128, 128) => (),
            _ => {
                bail!(
                    "Recalculate: the block size must be 4x4, 8x4, 8x8, 16x2, 16x8, 16x16, 32x16, \
                     32x32, 64x32, 64x64, 128x64, or 128x128."
                );
            }
        }
        if penalty_new > 256 {
            bail!("Recalculate: pnew must be between 0 and 256 (inclusive).");
        }
        if overlap_x > blk_size_x / 2 || overlap_y > blk_size_y / 2 {
            bail!(
                "Recalculate: overlap must be at most half of blksize, and overlapv must be at \
                 most half of blksizev"
            );
        }

        if divide_extra != DivideMode::None && (blk_size_x < 8 || blk_size_y < 8) {
            bail!("Recalculate: blksize and blksizev must be at least 8 when divide=True.");
        }

        if search_type == SearchType::Nstep {
            if search_param < 0 {
                search_param = 0;
            }
        } else if search_param < 1 {
            search_param = 1;
        }

        let info = super_.info();
        if overlap_x % (1 << info.format.sub_sampling_w()) > 0
            || overlap_y % (1 << info.format.sub_sampling_h()) > 0
        {
            bail!(
                "Recalculate: The requested overlap is incompatible with the super clip's \
                 subsampling."
            )
        }
        if divide_extra != DivideMode::None
            && (overlap_x % (2 << info.format.sub_sampling_w()) > 0
                || overlap_y % (2 << info.format.sub_sampling_h()) > 0)
        {
            bail!(
                "Recalculate: overlap and overlapv must be multiples of 2 or 4 when divide=True, \
                 depending on the super clip's subsampling."
            );
        }

        let evil = match super_.get_frame(0) {
            Ok(frame) => frame,
            Err(e) => {
                bail!(
                    "Recalculate: failed to retrieve first frame from super clip. Error message: \
                     {e}"
                );
            }
        };
        let super_props = evil.props();
        let super_props_err = "Recalculate: required properties not found in first frame of super \
                               clip. Maybe clip didn't come from mv.Super? Was the first frame \
                               trimmed away?";
        let super_props_err2 = "Recalculate: parameters from super clip appear to be wrong.";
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

        let mode_yuv = if chroma {
            MVPlaneSet::YUVPLANES
        } else {
            MVPlaneSet::YPLANE
        };
        if mode_yuv & super_mode_yuv != mode_yuv {
            bail!("Recalculate: super clip does not contain needed colour data.");
        }

        let pixel_max = (1u32 << info.format.bits_per_sample()) - 1;
        let th_sad = (th_sad as f64 * pixel_max as f64 / 255.0 + 0.5) as u64;
        let lambda = (lambda as f64 * pixel_max as f64 / 255.0 + 0.5) as u32;
        let vectors_data = MVAnalysisData::from_vector_clip(&vectors, "Recalculate", "vectors")?;

        // normalize threshold to block size
        let reference_block_size = 8 * 8;
        let mut th_sad = th_sad * (blk_size_x * blk_size_y) as u64 / reference_block_size;
        if chroma {
            th_sad +=
                th_sad / (vectors_data.x_ratio_uv.get() * vectors_data.y_ratio_uv.get()) as u64 * 2;
        }
        let mut motion_flags = MotionFlags::empty();
        if vectors_data.is_backward {
            motion_flags |= MotionFlags::IS_BACKWARD;
        }
        if chroma {
            motion_flags |= MotionFlags::USE_CHROMA_MOTION;
        }

        let resolution = match info.resolution {
            vapoursynth::prelude::Property::Variable => {
                bail!("Recalculate: variable resolution clips are not supported.")
            }
            vapoursynth::prelude::Property::Constant(res) => res,
        };
        let super_width = resolution.width;
        if super_height != vectors_data.height
            || super_width - 2 * super_hpad != vectors_data.width.get()
        {
            bail!("Recalculate: wrong frame size.");
        }
        let blk_x = (vectors_data.width.get() - overlap_x) / (blk_size_x - overlap_x);
        let blk_y = (vectors_data.height.get() - overlap_y) / (blk_size_y - overlap_y);

        let analysis_data = MVAnalysisData {
            blk_size_x: NonZeroUsize::new(blk_size_x)
                .ok_or_else(|| anyhow!("Recalculate: blksize must be greater than 0"))?,
            blk_size_y: NonZeroUsize::new(blk_size_y)
                .ok_or_else(|| anyhow!("Recalculate: blksizev must be greater than 0"))?,
            pel: super_pel,
            level_count: 1,
            delta_frame: vectors_data.delta_frame,
            is_backward: vectors_data.is_backward,
            motion_flags,
            width: vectors_data.width,
            height: vectors_data.height,
            overlap_x,
            overlap_y,
            blk_x: NonZeroUsize::new(blk_x).expect("block count should not be zero"),
            blk_y: NonZeroUsize::new(blk_y).expect("block count should not be zero"),
            bits_per_sample: NonZeroU8::new(info.format.bits_per_sample())
                .expect("VS should not return 0 BPP"),
            y_ratio_uv: vectors_data.y_ratio_uv,
            x_ratio_uv: vectors_data.x_ratio_uv,
            h_padding: super_hpad,
            v_padding: super_vpad,
        };
        let analysis_data_divided = (divide_extra != DivideMode::None).then(|| {
            let two = NonZeroUsize::new(2).expect("non-zero const");
            MVAnalysisData {
                blk_x: analysis_data.blk_x.saturating_mul(two),
                blk_y: analysis_data.blk_y.saturating_mul(two),
                blk_size_x: NonZeroUsize::new(analysis_data.blk_size_x.get() / 2)
                    .expect("cannot be zero"),
                blk_size_y: NonZeroUsize::new(analysis_data.blk_size_y.get() / 2)
                    .expect("cannot be zero"),
                overlap_x: analysis_data.overlap_x / 2,
                overlap_y: analysis_data.overlap_y / 2,
                level_count: analysis_data.level_count + 1,
                ..analysis_data
            }
        });

        Ok(Self {
            node: super_,
            info,
            th_sad,
            smooth,
            search_type,
            search_param,
            chroma,
            truemotion,
            lambda,
            penalty_new,
            dct_mode,
            divide_extra,
            meander,
            fields,
            tff,
            mode_yuv,
            super_hpad,
            super_vpad,
            super_pel,
            super_mode_yuv,
            super_levels,
            vectors,
            vectors_data,
            analysis_data,
            analysis_data_divided,
        })
    }

    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let vector_fields: GroupOfPlanes<T> = GroupOfPlanes::new(
            self.analysis_data.blk_size_x,
            self.analysis_data.blk_size_y,
            self.analysis_data.level_count,
            self.analysis_data.pel,
            self.analysis_data.motion_flags,
            self.analysis_data.overlap_x,
            self.analysis_data.overlap_y,
            self.analysis_data.blk_x,
            self.analysis_data.blk_y,
            self.analysis_data.x_ratio_uv,
            self.analysis_data.y_ratio_uv,
            self.divide_extra,
            // SAFETY: Cannot be zero
            unsafe { NonZeroU8::new_unchecked(self.info.format.bits_per_sample()) },
        )?;

        let mut ref_offsets = [0; 3];

        let mut ref_pitch = [0; 3];

        let offset = self.analysis_data.delta_frame;
        let nref = if offset > 0 {
            if self.analysis_data.is_backward {
                n as isize + offset
            } else {
                n as isize - offset
            }
        } else {
            -offset
        };

        let src = self
            .node
            .get_frame_filter(context, n)
            .expect("frame should exist");
        let src_props = src.props();

        let mut src_top_field = match src_props.get_int("_Field") {
            Ok(field) => field > 0,
            Err(_) if self.fields && self.tff.is_none() => {
                bail!(
                    "Recalculate: _Field property not found in input frame. Therefore, you must \
                     pass 'tff' argument."
                );
            }
            _ => false,
        };
        // if `tff` was passed, it overrides `_Field`.
        if let Some(tff) = self.tff {
            src_top_field = tff;
        }

        let src_planes = (
            plane_with_padding::<T>(&src, 0)?,
            if self.chroma {
                plane_with_padding::<T>(&src, 1).ok()
            } else {
                None
            },
            if self.chroma {
                plane_with_padding::<T>(&src, 2).ok()
            } else {
                None
            },
        );
        let src_pitches = [
            src.stride(0),
            if self.chroma { src.stride(1) } else { 0 },
            if self.chroma { src.stride(2) } else { 0 },
        ];

        let fake_gop = FakeGroupOfPlanes::new(&self.analysis_data);

        todo!()
    }
}

impl<'core> Filter<'core> for Recalculate<'core> {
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
        self.vectors.request_frame_filter(context, n);

        let offset = self.analysis_data.delta_frame;
        let nref = if offset > 0 {
            if self.analysis_data.is_backward {
                n as isize + offset
            } else {
                n as isize - offset
            }
        } else {
            -offset
        };

        if let Ok(nref) = usize::try_from(nref)
            && nref < self.info.num_frames
        {
            if n < nref {
                self.node.request_frame_filter(context, n);
                self.node.request_frame_filter(context, nref);
            } else {
                self.node.request_frame_filter(context, nref);
                self.node.request_frame_filter(context, n);
            }
        } else {
            // too close to beginning/end of clip
            self.node.request_frame_filter(context, n);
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
        match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Recalculate: does not support clips greater than 16 bits"),
        }
    }
}
