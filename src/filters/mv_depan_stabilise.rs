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

pub struct DepanStabilise;

impl DepanStabilise {
    pub fn new<'core>(
        clip: Node<'core>,
        data: Node<'core>,
        cutoff: Option<f64>,
        damping: Option<f64>,
        initzoom: Option<f64>,
        addzoom: Option<i64>,
        prev: Option<i64>,
        next: Option<i64>,
        mirror: Option<i64>,
        blur: Option<i64>,
        dxmax: Option<f64>,
        dymax: Option<f64>,
        zoommax: Option<f64>,
        rotmax: Option<f64>,
        subpixel: Option<i64>,
        pixaspect: Option<f64>,
        fitlast: Option<i64>,
        tzoom: Option<f64>,
        info: Option<i64>,
        method: Option<i64>,
        fields: Option<i64>,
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

impl<'core> Filter<'core> for DepanStabilise {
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
