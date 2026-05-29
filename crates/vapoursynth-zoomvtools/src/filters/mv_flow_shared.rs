use std::num::NonZeroUsize;

use anyhow::Result;
use vapoursynth::{core::CoreRef, map::OwnedMap, node::Node, prelude::API};
use zoomvtools::Subpel;

use crate::{
    PLUGIN_IDENTIFIER,
    filters::{
        MVAnalysisData, mv_analyse::read_mv_analysis_data_from_vector_clip,
        validation_common::read_super_clip_basic_props,
    },
};
pub(crate) struct FlowVectorPairData {
    pub(crate) bw: MVAnalysisData,
    pub(crate) fw: MVAnalysisData,
}

pub(crate) fn read_flow_super_props<'core>(
    super_clip: &Node<'core>,
    filter_name: &str,
) -> Result<(NonZeroUsize, usize, Subpel)> {
    read_super_clip_basic_props(super_clip, filter_name)
}

pub(crate) fn read_flow_vector_data<'core>(
    vectors: &Node<'core>,
    filter_name: &str,
    vector_name: &str,
) -> Result<MVAnalysisData> {
    read_mv_analysis_data_from_vector_clip(vectors, filter_name, vector_name)
}

pub(crate) fn read_flow_vector_pair_data<'core>(
    mvbw: &Node<'core>,
    mvfw: &Node<'core>,
    filter_name: &str,
) -> Result<FlowVectorPairData> {
    Ok(FlowVectorPairData {
        bw: read_flow_vector_data(mvbw, filter_name, "mvbw")?,
        fw: read_flow_vector_data(mvfw, filter_name, "mvfw")?,
    })
}

pub(crate) fn finest_or_super<'core>(
    api: API,
    core: CoreRef<'core>,
    super_clip: &Node<'core>,
    pel: Subpel,
) -> Result<Node<'core>> {
    if pel == Subpel::Full {
        return Ok(super_clip.clone());
    }

    let plugin = core
        .get_plugin_by_id(PLUGIN_IDENTIFIER)?
        .expect("our own plugin should exist");
    let mut args = OwnedMap::new(api);
    args.set_node("super_clip", super_clip)?;
    Ok(plugin.invoke("Finest", &args)?.get_video_node("clip")?)
}
