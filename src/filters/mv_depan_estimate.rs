#![allow(warnings, reason = "not yet implemented")]

use anyhow::Result;
use vapoursynth::{
    core::CoreRef,
    frame::FrameRef,
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::API,
    video_info::VideoInfo,
};

pub struct DepanEstimate;

impl DepanEstimate {
    pub fn new<'core>(
        clip: Node<'core>,
        trust: Option<f64>,
        winx: Option<i64>,
        winy: Option<i64>,
        wleft: Option<i64>,
        wtop: Option<i64>,
        dxmax: Option<i64>,
        dymax: Option<i64>,
        zoommax: Option<f64>,
        stab: Option<f64>,
        pixaspect: Option<f64>,
        info: Option<i64>,
        show: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        todo!()
    }

    fn get_frame_internal<'core>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        todo!()
    }
}

impl<'core> Filter<'core> for DepanEstimate {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        todo!()
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        _context: FrameContext,
        _n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        todo!()
    }

    fn get_frame(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        _context: FrameContext,
        _n: usize,
    ) -> Result<FrameRef<'core>> {
        todo!()
    }
}
