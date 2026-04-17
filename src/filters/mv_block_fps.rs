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

pub struct BlockFPS;

impl BlockFPS {
    pub fn new<'core>(
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mode: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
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

impl<'core> Filter<'core> for BlockFPS {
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
