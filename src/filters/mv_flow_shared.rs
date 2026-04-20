#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Result, anyhow};
use vapoursynth::node::Node;

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    params::Subpel,
    resize::SimpleResize,
    util::{get_dbg, get_dbg_mut},
};

pub(crate) struct ResizedVectorPair {
    pub(crate) vx_full: Vec<i16>,
    pub(crate) vy_full: Vec<i16>,
}

pub(crate) fn read_flow_super_props<'core>(
    super_clip: &Node<'core>,
    filter_name: &str,
) -> Result<(NonZeroUsize, usize, Subpel)> {
    let evil = super_clip.get_frame(0).map_err(|err| {
        anyhow!(
            "{filter_name}: failed to retrieve first frame from super clip. Error message: {err}"
        )
    })?;

    let props = evil.props();
    let missing = format!(
        "{filter_name}: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
    let invalid = format!("{filter_name}: parameters from super clip appear to be wrong.");

    let super_height = NonZeroUsize::new(
        usize::try_from(
            props
                .get_int("Super_height")
                .map_err(|_| anyhow!(missing.clone()))?,
        )
        .map_err(|_| anyhow!(invalid.clone()))?,
    )
    .ok_or_else(|| anyhow!(invalid.clone()))?;

    let super_hpad = usize::try_from(
        props
            .get_int("Super_hpad")
            .map_err(|_| anyhow!(missing.clone()))?,
    )
    .map_err(|_| anyhow!(invalid.clone()))?;

    let super_pel = Subpel::try_from(props.get_int("Super_pel").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;

    Ok((super_height, super_hpad, super_pel))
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
            *get_dbg_mut(&mut vx, bx + by * blk_x_padded) = block.vector.x as i16;
            *get_dbg_mut(&mut vy, bx + by * blk_x_padded) = block.vector.y as i16;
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
            let vx_right = (*get_dbg(vx_small, row * blk_x_padded + blk_x - 1)).min(0);
            let vy_right = *get_dbg(vy_small, row * blk_x_padded + blk_x - 1);
            for col in blk_x..blk_x_padded {
                *get_dbg_mut(vx_small, row * blk_x_padded + col) = vx_right;
                *get_dbg_mut(vy_small, row * blk_x_padded + col) = vy_right;
            }
        }
    }

    if blk_y_padded > blk_y {
        for col in 0..blk_x_padded {
            // RATIONALE: Match C `CheckAndPadSmallY`: cloned cells past bottom edge must not
            // point farther down than last real block, so copied vertical component is clamped to
            // a non-positive value while horizontal component is preserved.
            let vx_bottom = *get_dbg(vx_small, blk_x_padded * (blk_y - 1) + col);
            let vy_bottom = (*get_dbg(vy_small, blk_x_padded * (blk_y - 1) + col)).min(0);
            for row in blk_y..blk_y_padded {
                *get_dbg_mut(vx_small, blk_x_padded * row + col) = vx_bottom;
                *get_dbg_mut(vy_small, blk_x_padded * row + col) = vy_bottom;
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

pub(crate) fn resize_vector_pair(
    upsizer: &SimpleResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    height: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
) -> ResizedVectorPair {
    let mut vx_full = vec![0i16; vec_pitch.get() * height.get()];
    let mut vy_full = vec![0i16; vec_pitch.get() * height.get()];
    upsizer.resize_i16(&mut vx_full, vec_pitch, vx_small, blk_stride, true);
    upsizer.resize_i16(&mut vy_full, vec_pitch, vy_small, blk_stride, false);
    ResizedVectorPair { vx_full, vy_full }
}
