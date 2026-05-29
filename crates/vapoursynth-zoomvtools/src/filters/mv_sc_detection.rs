#[cfg(test)]
mod tests;

use anyhow::{Result, bail};
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::API,
    video_info::VideoInfo,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData, mv_analyse::PROP_VECTORS,
        validation_common::validate_non_negative_scene_thresholds,
    },
};
use zoomvtools::filters::sc_detection::SCDetection as CoreSCDetection;

pub struct SCDetection<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    is_backward: bool,
    core: CoreSCDetection,
}

impl<'core> SCDetection<'core> {
    pub fn new(
        clip: Node<'core>,
        vectors: Node<'core>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let info = clip.info();
        validate_non_negative_scene_thresholds(thscd1, thscd2, "SCDetection")?;
        let vectors_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &vectors,
            "SCDetection",
            "vectors",
        )?;
        let is_backward = vectors_data.is_backward;
        let core = CoreSCDetection::new(
            vectors_data,
            thscd1.map(|scd| scd as u64),
            thscd2.map(|scd| scd as u64),
        )?;

        Ok(Self {
            node: clip,
            info,
            vectors,
            vectors_data,
            is_backward,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_sc_detection::get_frame_internal")
    )]
    fn get_frame_internal(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
            .get_frame_filter(context, n)
            .expect("frame is present");
        let mut dst = FrameRefMut::copy_of(core, &src);

        let vectors = self
            .vectors
            .get_frame_filter(context, n)
            .expect("frame is present");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(vectors.props().get_data(PROP_VECTORS)?)?;
        drop(vectors);

        let prop_name = scene_change_prop_name(self.is_backward);
        let scene_change = i64::from(self.core.scene_change(&fake_gop));

        dst.props_mut().set_int(prop_name, scene_change)?;

        Ok(dst.into())
    }
}

#[inline]
const fn scene_change_prop_name(is_backward: bool) -> &'static str {
    if is_backward {
        "_SceneChangeNext"
    } else {
        "_SceneChangePrev"
    }
}

impl<'core> Filter<'core> for SCDetection<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        vec![self.info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        self.vectors.request_frame_filter(context, n);
        self.node.request_frame_filter(context, n);
        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| {
            if self.info.format.bytes_per_sample() > 2 {
                bail!("SCDetection: does not support clips greater than 16 bits");
            }

            self.get_frame_internal(core, context, n)
        })
    }
}
