#[cfg(test)]
mod tests;

use std::num::NonZeroU8;

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily as VsColorFamily, Format, SampleType as VsSampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::API,
};

use crate::{
    filters::validation_common::read_super_clip_props,
    params::{DctMode, DivideMode, PenaltyScaling, SearchType},
    util::Pixel,
};
pub use zoomvtools::analysis::{MVAnalysisData, PROP_MVANALYSISDATA, PROP_VECTORS};
use zoomvtools::filters::analyse::{Analyse as CoreAnalyse, AnalyseOptions};

pub(crate) fn read_mv_analysis_data_from_vector_clip<'core>(
    vectors: &Node<'core>,
    filter_name: &str,
    vector_name: &str,
) -> Result<MVAnalysisData> {
    let first_frame = match vectors.get_frame(0) {
        Ok(frame) => frame,
        Err(e) => {
            bail!(
                "{filter_name}: failed to retrieve first frame from {vector_name}. Error message: {e}"
            );
        }
    };
    let props = first_frame.props();
    let data = props.get_data(PROP_MVANALYSISDATA)?;
    MVAnalysisData::from_bytes(data, filter_name, vector_name)
}

#[allow(
    dead_code,
    reason = "cached wrapper metadata keeps existing constructor tests stable during the core Analyse migration"
)]
#[derive(Debug)]
pub struct Analyse<'core> {
    node: Node<'core>,
    core: CoreAnalyse,
    search_type: SearchType,
    search_type_coarse: SearchType,
    search_param: i32,
    pel_search: i32,
    lambda: u32,
    lambda_sad: u32,
    penalty_level: PenaltyScaling,
    global: bool,
    penalty_new: u16,
    penalty_zero: u16,
    penalty_global: u16,
    dct_mode: DctMode,
    divide_extra: DivideMode,
    bad_sad: u64,
    bad_range: i32,
    meander: bool,
    try_many: bool,
    fields: bool,
    tff: Option<bool>,
    analysis_data: MVAnalysisData,
    analysis_data_divided: Option<MVAnalysisData>,
    format: Format<'core>,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: zoomvtools::params::Subpel,
    super_mode_yuv: zoomvtools::params::MVPlaneSet,
    super_levels: usize,
}

impl<'core> Analyse<'core> {
    pub fn new(
        super_: Node<'core>,
        blksize: Option<i64>,
        blksizev: Option<i64>,
        levels: Option<i64>,
        search: Option<i64>,
        searchparam: Option<i64>,
        pelsearch: Option<i64>,
        isb: Option<i64>,
        lambda: Option<i64>,
        chroma: Option<i64>,
        delta: Option<i64>,
        truemotion: Option<i64>,
        lsad: Option<i64>,
        plevel: Option<i64>,
        global: Option<i64>,
        pnew: Option<i64>,
        pzero: Option<i64>,
        pglobal: Option<i64>,
        overlap: Option<i64>,
        overlapv: Option<i64>,
        divide: Option<i64>,
        badsad: Option<i64>,
        badrange: Option<i64>,
        meander: Option<i64>,
        trymany: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
        search_coarse: Option<i64>,
        dct: Option<i64>,
    ) -> Result<Self> {
        let info = super_.info();
        let format = info.format;
        let options = AnalyseOptions {
            blk_size_x: blksize.map(usize::try_from).transpose()?,
            blk_size_y: blksizev.map(usize::try_from).transpose()?,
            levels: levels.map(usize::try_from).transpose()?,
            search_type: search.map(SearchType::try_from).transpose()?,
            search_param: searchparam.map(i32::try_from).transpose()?,
            pel_search: pelsearch.map(usize::try_from).transpose()?,
            is_backward: isb.is_some_and(|isb| isb > 0),
            lambda: lambda.map(u32::try_from).transpose()?,
            chroma: chroma.map(|chroma| chroma > 0),
            delta_frame: delta.map_or(Ok(1), isize::try_from)?,
            truemotion: truemotion.is_none_or(|truemotion| truemotion > 0),
            lambda_sad: lsad.map(u32::try_from).transpose()?,
            penalty_level: plevel.map(PenaltyScaling::try_from).transpose()?,
            global: global.map(|global| global > 0),
            penalty_new: pnew.map(u16::try_from).transpose()?,
            penalty_zero: pzero.map(u16::try_from).transpose()?,
            penalty_global: pglobal.map(u16::try_from).transpose()?,
            overlap_x: overlap.map(usize::try_from).transpose()?,
            overlap_y: overlapv.map(usize::try_from).transpose()?,
            divide_extra: divide.map(DivideMode::try_from).transpose()?,
            bad_sad: badsad.map(u64::try_from).transpose()?,
            bad_range: badrange.map(i32::try_from).transpose()?,
            meander: meander.is_none_or(|meander| meander > 0),
            try_many: trymany.is_some_and(|trymany| trymany > 0),
            fields: fields.is_some_and(|fields| fields > 0),
            tff: tff.map(|tff| tff > 0),
            search_type_coarse: search_coarse.map(SearchType::try_from).transpose()?,
            dct_mode: dct.map(DctMode::try_from).transpose()?,
        };
        let core = CoreAnalyse::new(
            core_video_info(info)?,
            read_super_clip_props(&super_, "Analyse")?.into(),
            options,
        )?;
        let super_info = core.super_info();

        Ok(Self {
            node: super_,
            search_type: core.search_type(),
            search_type_coarse: core.search_type_coarse(),
            search_param: core.search_param(),
            pel_search: core.pel_search(),
            lambda: core.lambda(),
            lambda_sad: core.lambda_sad(),
            penalty_level: core.penalty_level(),
            global: core.global(),
            penalty_new: core.penalty_new(),
            penalty_zero: core.penalty_zero(),
            penalty_global: core.penalty_global(),
            dct_mode: core.dct_mode(),
            divide_extra: core.divide_extra(),
            bad_sad: core.bad_sad(),
            bad_range: core.bad_range(),
            meander: core.meander(),
            try_many: core.try_many(),
            fields: core.fields(),
            tff: core.tff(),
            analysis_data: core.analysis_data(),
            analysis_data_divided: core.analysis_data_divided(),
            core,
            format,
            super_hpad: super_info.hpad,
            super_vpad: super_info.vpad,
            super_pel: super_info.pel,
            super_mode_yuv: super_info.mode_yuv,
            super_levels: super_info.levels,
        })
    }

    #[must_use]
    #[inline]
    #[allow(
        dead_code,
        reason = "available for wrapper-local tests and future callers"
    )]
    pub(crate) const fn core(&self) -> &CoreAnalyse {
        &self.core
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_analyse::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
            .get_frame_filter(context, n)
            .ok_or_else(|| anyhow!("Analyse: get_frame_filter past end of video"))?;
        let src_top_field = read_top_field(&src, self.core.fields(), self.core.tff(), n)?;

        let (reference_owned, ref_top_field) = if let Some(nref) =
            self.core.reference_frame_number(n)
        {
            let reference = self
                .node
                .get_frame_filter(context, nref)
                .ok_or_else(|| anyhow!("Analyse: get_frame_filter ref past end of video"))?;
            let ref_top_field = read_top_field(&reference, self.core.fields(), self.core.tff(), n)?;
            (
                Some(crate::util::owned_frame_from_vs::<T>(
                    &reference,
                    self.format.plane_count(),
                )?),
                Some(ref_top_field),
            )
        } else {
            (None, None)
        };

        let src_owned = crate::util::owned_frame_from_vs::<T>(&src, self.format.plane_count())?;
        let output = self.core.analyse_frame(
            n,
            &src_owned,
            reference_owned.as_ref(),
            Some(src_top_field),
            ref_top_field,
        )?;

        let mut dest = FrameRefMut::copy_of(core, &src);
        crate::util::copy_owned_frame_to_vs(&output.frame, &mut dest, self.format.plane_count())?;
        let mut dest_props = dest.props_mut();
        dest_props.set_data(PROP_MVANALYSISDATA, &output.analysis_data.bytes())?;
        dest_props.set_data(PROP_VECTORS, &output.vectors.block_data)?;

        Ok(dest.into())
    }
}

impl<'core> Filter<'core> for Analyse<'core> {
    fn video_info(
        &self,
        _api: API,
        _core: CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        vec![self.node.info()]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> std::result::Result<Option<FrameRef<'core>>, anyhow::Error> {
        if let Some(nref) = self.core.reference_frame_number(n) {
            if n < nref {
                self.node.request_frame_filter(context, n);
                self.node.request_frame_filter(context, nref);
            } else {
                self.node.request_frame_filter(context, nref);
                self.node.request_frame_filter(context, n);
            }
        } else {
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
    ) -> std::result::Result<FrameRef<'core>, anyhow::Error> {
        crate::trace_support::with_trace(|| match self.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Analyse: does not support clips greater than 16 bits"),
        })
    }
}

fn core_video_info<'core>(
    info: vapoursynth::video_info::VideoInfo<'core>,
) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        vapoursynth::prelude::Property::Variable => {
            bail!("Analyse: variable resolution input clips are not supported")
        }
        vapoursynth::prelude::Property::Constant(resolution) => resolution,
    };
    let format = info.format;
    if format.bits_per_sample() > 16 {
        bail!("Analyse: input clip must be 8-16 bits");
    }
    if format.sample_type() != VsSampleType::Integer {
        bail!("Analyse: input clip must be integer super_format");
    }
    let color_family = match format.color_family() {
        VsColorFamily::Gray => zoomvtools::video::ColorFamily::Gray,
        VsColorFamily::YUV => zoomvtools::video::ColorFamily::Yuv,
        _ => bail!("Analyse: input clip must be GRAY, 420, 422, 440, or 444"),
    };

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family,
            sample_type: zoomvtools::video::SampleType::Integer,
            bits_per_sample: NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: NonZeroU8::new(format.bytes_per_sample())
                .expect("VapourSynth byte size cannot be zero"),
            sub_sampling_w: format.sub_sampling_w(),
            sub_sampling_h: format.sub_sampling_h(),
        },
        resolution: zoomvtools::video::Resolution {
            width: resolution.width,
            height: resolution.height,
        },
        num_frames: info.num_frames,
    })
}

fn read_top_field(frame: &FrameRef<'_>, fields: bool, tff: Option<bool>, n: usize) -> Result<bool> {
    if let Some(tff) = tff {
        return Ok((tff as u8 ^ (n % 2) as u8) > 0);
    }

    match frame.props().get_int("_Field") {
        Ok(field) => Ok(field > 0),
        Err(_) if fields => bail!(
            "Analyse: _Field property not found in input frame. Therefore, you must pass tff argument."
        ),
        Err(_) => Ok(false),
    }
}
