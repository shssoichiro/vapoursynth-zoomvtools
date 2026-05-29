#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "retained for wrapper-local flow helper tests during the core Flow* migration"
    )
)]

#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Result, anyhow};
use vapoursynth::{core::CoreRef, map::OwnedMap, node::Node, prelude::API};

use crate::{
    PLUGIN_IDENTIFIER,
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData, mv_analyse::read_mv_analysis_data_from_vector_clip,
        validation_common::read_super_clip_basic_props,
    },
    params::Subpel,
    resize::SimpleResize,
};
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;

#[allow(
    dead_code,
    reason = "kept for wrapper-local flow interpolation tests during the core Flow* migration"
)]
pub(crate) struct ResizedVectorPair {
    pub(crate) vx_full: Vec<i16>,
    pub(crate) vy_full: Vec<i16>,
}

#[allow(
    dead_code,
    reason = "kept for wrapper-local flow interpolation tests during the core Flow* migration"
)]
pub(crate) struct FlowVectorGeometry {
    pub(crate) blk_x_padded: NonZeroUsize,
    pub(crate) blk_y_padded: NonZeroUsize,
    pub(crate) width_padded: NonZeroUsize,
    pub(crate) height_padded: NonZeroUsize,
    pub(crate) width_padded_uv: NonZeroUsize,
    pub(crate) height_padded_uv: NonZeroUsize,
    pub(crate) width_uv: NonZeroUsize,
    pub(crate) height_uv: NonZeroUsize,
    pub(crate) x_ratio_uv: NonZeroUsize,
    pub(crate) y_ratio_uv: NonZeroUsize,
    pub(crate) vector_pitch: NonZeroUsize,
    pub(crate) vector_pitch_uv: NonZeroUsize,
    pub(crate) upsizer: SimpleResize,
    pub(crate) upsizer_uv: Option<SimpleResize>,
}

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

pub(crate) fn build_flow_vector_geometry(
    data: &MVAnalysisData,
    include_chroma: bool,
    filter_name: &str,
) -> Result<FlowVectorGeometry> {
    let error = || anyhow!("{filter_name}: wrong source or super clip frame size.");

    let mut blk_x_padded = data.blk_x.get();
    while blk_x_padded * (data.blk_size_x.get() - data.overlap_x) + data.overlap_x
        < data.width.get()
    {
        blk_x_padded += 1;
    }

    let mut blk_y_padded = data.blk_y.get();
    while blk_y_padded * (data.blk_size_y.get() - data.overlap_y) + data.overlap_y
        < data.height.get()
    {
        blk_y_padded += 1;
    }

    let blk_x_padded = NonZeroUsize::new(blk_x_padded).ok_or_else(error)?;
    let blk_y_padded = NonZeroUsize::new(blk_y_padded).ok_or_else(error)?;
    let width_padded = NonZeroUsize::new(
        blk_x_padded.get() * (data.blk_size_x.get() - data.overlap_x) + data.overlap_x,
    )
    .ok_or_else(error)?;
    let height_padded = NonZeroUsize::new(
        blk_y_padded.get() * (data.blk_size_y.get() - data.overlap_y) + data.overlap_y,
    )
    .ok_or_else(error)?;

    let x_ratio_uv = NonZeroUsize::from(data.x_ratio_uv);
    let y_ratio_uv = NonZeroUsize::from(data.y_ratio_uv);
    let width_padded_uv =
        NonZeroUsize::new(width_padded.get() / x_ratio_uv.get()).ok_or_else(error)?;
    let height_padded_uv =
        NonZeroUsize::new(height_padded.get() / y_ratio_uv.get()).ok_or_else(error)?;
    let width_uv = NonZeroUsize::new(data.width.get() / x_ratio_uv.get()).ok_or_else(error)?;
    let height_uv = NonZeroUsize::new(data.height.get() / y_ratio_uv.get()).ok_or_else(error)?;
    let vector_pitch = NonZeroUsize::new((width_padded.get() + 15) & !15).ok_or_else(error)?;
    let vector_pitch_uv =
        NonZeroUsize::new((width_padded_uv.get() + 15) & !15).ok_or_else(error)?;

    let upsizer = SimpleResize::new(
        width_padded,
        height_padded,
        blk_x_padded,
        blk_y_padded,
        data.width,
        data.height,
        data.pel,
    );
    let upsizer_uv = include_chroma.then(|| {
        SimpleResize::new(
            width_padded_uv,
            height_padded_uv,
            blk_x_padded,
            blk_y_padded,
            width_uv,
            height_uv,
            data.pel,
        )
    });

    Ok(FlowVectorGeometry {
        blk_x_padded,
        blk_y_padded,
        width_padded,
        height_padded,
        width_padded_uv,
        height_padded_uv,
        width_uv,
        height_uv,
        x_ratio_uv,
        y_ratio_uv,
        vector_pitch,
        vector_pitch_uv,
        upsizer,
        upsizer_uv,
    })
}

pub(crate) fn make_vector_small_masks(
    fake_gop: &FakeGroupOfPlanes,
    blk_x: usize,
    blk_y: usize,
    blk_x_padded: usize,
    blk_y_padded: usize,
) -> (Vec<i16>, Vec<i16>) {
    let mut vx = vec![0; blk_x_padded * blk_y_padded];
    let mut vy = vec![0; blk_x_padded * blk_y_padded];

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            *semisafe_get_mut(&mut vx, bx + by * blk_x_padded) = block.vector.x as i16;
            *semisafe_get_mut(&mut vy, bx + by * blk_x_padded) = block.vector.y as i16;
        }
    }

    (vx, vy)
}

pub(crate) fn check_and_pad_small_vectors(
    vx_small: &mut [i16],
    vy_small: &mut [i16],
    blk_x_padded: usize,
    blk_y_padded: usize,
    blk_x: usize,
    blk_y: usize,
) {
    if blk_x_padded > blk_x {
        for row in 0..blk_y {
            // RATIONALE: Match C `CheckAndPadSmallY`: cloned cells past right edge must not point
            // farther right than last real block, so copied horizontal component is clamped to a
            // non-positive value while vertical component is preserved.
            let vx_right = (*semisafe_get(vx_small, row * blk_x_padded + blk_x - 1)).min(0);
            let vy_right = *semisafe_get(vy_small, row * blk_x_padded + blk_x - 1);
            for col in blk_x..blk_x_padded {
                *semisafe_get_mut(vx_small, row * blk_x_padded + col) = vx_right;
                *semisafe_get_mut(vy_small, row * blk_x_padded + col) = vy_right;
            }
        }
    }

    if blk_y_padded > blk_y {
        for col in 0..blk_x_padded {
            // RATIONALE: Match C `CheckAndPadSmallY`: cloned cells past bottom edge must not
            // point farther down than last real block, so copied vertical component is clamped to
            // a non-positive value while horizontal component is preserved.
            let vx_bottom = *semisafe_get(vx_small, blk_x_padded * (blk_y - 1) + col);
            let vy_bottom = (*semisafe_get(vy_small, blk_x_padded * (blk_y - 1) + col)).min(0);
            for row in blk_y..blk_y_padded {
                *semisafe_get_mut(vx_small, blk_x_padded * row + col) = vx_bottom;
                *semisafe_get_mut(vy_small, blk_x_padded * row + col) = vy_bottom;
            }
        }
    }
}

pub(crate) fn vector_small_mask_y_to_uv(v_small_y: &[i16], ratio_uv: usize) -> Vec<i16> {
    v_small_y
        .iter()
        .map(|value| if ratio_uv == 2 { *value >> 1 } else { *value })
        .collect()
}

#[allow(
    dead_code,
    reason = "kept for wrapper-local flow interpolation tests during the core Flow* migration"
)]
pub(crate) fn resize_vector_pair(
    upsizer: &SimpleResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    _height: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
) -> ResizedVectorPair {
    let vx_full = upsizer.resize_i16_to_vec(vec_pitch, vx_small, blk_stride, true);
    let vy_full = upsizer.resize_i16_to_vec(vec_pitch, vy_small, blk_stride, false);
    ResizedVectorPair { vx_full, vy_full }
}
