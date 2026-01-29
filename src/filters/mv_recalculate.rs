use vapoursynth::{node::Node, plugins::Filter};

#[derive(Debug)]
pub struct Recalculate<'core> {
    /// Analyse clip
    _node: Node<'core>,
}

impl<'core> Filter<'core> for Recalculate<'core> {
    #[expect(unused_variables)]
    fn video_info(
        &self,
        api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        todo!()
    }

    #[expect(unused_variables)]
    fn get_frame_initial(
        &self,
        api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> anyhow::Result<Option<vapoursynth::prelude::FrameRef<'core>>> {
        todo!()
    }

    #[expect(unused_variables)]
    fn get_frame(
        &self,
        api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> anyhow::Result<vapoursynth::prelude::FrameRef<'core>> {
        todo!()
    }
}
