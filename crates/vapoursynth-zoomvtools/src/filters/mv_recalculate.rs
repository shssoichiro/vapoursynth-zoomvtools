#[cfg(test)]
mod tests;

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily as VsColorFamily, SampleType as VsSampleType},
    frame::FrameRefMut,
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, FrameRef},
    video_info::VideoInfo,
};

use crate::{
    filters::{
        mv_analyse::{PROP_MVANALYSISDATA, PROP_VECTORS},
        validation_common::read_super_clip_props,
    },
    params::{DctMode, DivideMode, SearchType},
    util::Pixel,
};
use zoomvtools::filters::recalculate::{
    Recalculate as CoreRecalculate, RecalculateOptions, RecalculateResult,
};

#[derive(Debug)]
pub struct Recalculate<'core> {
    node: Node<'core>,
    format: vapoursynth::format::Format<'core>,
    vectors: Node<'core>,
    core: CoreRecalculate,
    tff: Option<bool>,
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
        let info = super_.info();
        let format = info.format;
        let core = CoreRecalculate::new(
            core_video_info(info, "Recalculate")?,
            read_super_clip_props(&super_, "Recalculate")?.into(),
            crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
                &vectors,
                "Recalculate",
                "vectors",
            )?,
            RecalculateOptions {
                th_sad: thsad.map(u64::try_from).transpose()?,
                smooth: smooth.map(|smooth| smooth > 0),
                blk_size_x: blksize.map(usize::try_from).transpose()?,
                blk_size_y: blksizev.map(usize::try_from).transpose()?,
                search_type: search.map(SearchType::try_from).transpose()?,
                search_param: searchparam.map(i32::try_from).transpose()?,
                lambda: lambda.map(u32::try_from).transpose()?,
                chroma: chroma.map(|chroma| chroma > 0),
                truemotion: truemotion.is_none_or(|truemotion| truemotion > 0),
                penalty_new: pnew.map(u16::try_from).transpose()?,
                overlap_x: overlap.map(usize::try_from).transpose()?,
                overlap_y: overlapv.map(usize::try_from).transpose()?,
                divide_extra: divide.map(DivideMode::try_from).transpose()?,
                meander: meander.is_none_or(|meander| meander > 0),
                fields: fields.is_some_and(|fields| fields > 0),
                dct_mode: dct.map(DctMode::try_from).transpose()?,
            },
        )?;

        Ok(Self {
            node: super_,
            format,
            vectors,
            core,
            tff: tff.map(|tff| tff > 0),
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_recalculate::get_frame_internal")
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
            .expect("frame should exist");
        let src_top_field = read_top_field(
            &src,
            self.core.fields(),
            self.tff,
            n,
            false,
            "Recalculate: _Field property not found in input frame. Therefore, you must pass 'tff' argument.",
        )?;
        let src_view = crate::util::frame_view_from_vs::<T>(&src, self.format.plane_count())?;

        let mv_frame = self
            .vectors
            .get_frame_filter(context, n)
            .expect("frame should exist");
        let mv_frame_props = mv_frame.props();
        let vectors_data = mv_frame_props.get_data(PROP_VECTORS)?;

        let output = if let Some(nref) = self.core.reference_frame_number(n) {
            let reference = self
                .node
                .get_frame_filter(context, nref)
                .ok_or_else(|| anyhow!("Recalculate: get_frame_filter ref past end of video"))?;
            let ref_top_field = read_top_field(
                &reference,
                self.core.fields(),
                self.tff,
                n,
                true,
                "Recalculate: _Field property not found in input frame. Therefore, you must pass tff argument.",
            )?;
            let reference_view =
                crate::util::frame_view_from_vs::<T>(&reference, self.format.plane_count())?;
            self.core.recalculate_frame(
                &src_view,
                Some(&reference_view),
                vectors_data,
                Some(src_top_field),
                Some(ref_top_field),
            )?
        } else {
            self.core
                .recalculate_frame(&src_view, None, vectors_data, Some(src_top_field), None)?
        };

        build_recalculate_output_frame(core, &src, &output)
    }
}

impl<'core> Filter<'core> for Recalculate<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        vec![self.node.info()]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> anyhow::Result<Option<FrameRef<'core>>> {
        self.vectors.request_frame_filter(context, n);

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
    ) -> anyhow::Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Recalculate: does not support clips greater than 16 bits"),
        })
    }
}

fn build_recalculate_output_frame<'core>(
    core: CoreRef<'core>,
    src: &FrameRef<'core>,
    output: &RecalculateResult,
) -> Result<FrameRef<'core>> {
    let mut dest = FrameRefMut::copy_of(core, src);
    let mut dest_props = dest.props_mut();
    dest_props.set_data(PROP_MVANALYSISDATA, &output.analysis_data.bytes())?;
    dest_props.set_data(PROP_VECTORS, &output.vectors.block_data)?;
    Ok(dest.into())
}

fn core_video_info<'core>(
    info: vapoursynth::video_info::VideoInfo<'core>,
    filter_name: &str,
) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        vapoursynth::prelude::Property::Variable => {
            bail!("{filter_name}: variable resolution input clips are not supported")
        }
        vapoursynth::prelude::Property::Constant(resolution) => resolution,
    };
    let format = info.format;
    if format.bits_per_sample() > 16 {
        bail!("{filter_name}: input clip must be 8-16 bits");
    }
    if format.sample_type() != VsSampleType::Integer {
        bail!("{filter_name}: input clip must be integer super_format");
    }
    let color_family = match format.color_family() {
        VsColorFamily::Gray => zoomvtools::video::ColorFamily::Gray,
        VsColorFamily::YUV => zoomvtools::video::ColorFamily::Yuv,
        _ => bail!("{filter_name}: input clip must be GRAY, 420, 422, 440, or 444"),
    };

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family,
            sample_type: zoomvtools::video::SampleType::Integer,
            bits_per_sample: std::num::NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: std::num::NonZeroU8::new(format.bytes_per_sample())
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

fn read_top_field(
    frame: &FrameRef<'_>,
    fields: bool,
    tff: Option<bool>,
    n: usize,
    is_reference: bool,
    missing_message: &str,
) -> Result<bool> {
    if let Some(tff) = tff {
        return Ok(if is_reference {
            (tff as u8 ^ (n % 2) as u8) > 0
        } else {
            tff
        });
    }

    match frame.props().get_int("_Field") {
        Ok(field) => Ok(field > 0),
        Err(_) if fields => bail!("{}", missing_message),
        Err(_) => Ok(false),
    }
}
