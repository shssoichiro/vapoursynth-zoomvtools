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

pub struct DepanAnalyse;

impl DepanAnalyse {
    pub fn new<'core>(
        clip: Node<'core>,
        vectors: Node<'core>,
        mask: Option<Node<'core>>,
        zoom: Option<i64>,
        rot: Option<i64>,
        pixaspect: Option<f64>,
        error: Option<f64>,
        info: Option<i64>,
        wrong: Option<f64>,
        zerow: Option<f64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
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

impl<'core> Filter<'core> for DepanAnalyse {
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
