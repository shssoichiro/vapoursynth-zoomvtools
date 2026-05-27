#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::MVAnalysisData,
    mv::MotionVector,
    params::{MotionFlags, Subpel},
};

use super::{
    build_flow_vector_geometry, check_and_pad_small_vectors, make_vector_small_masks,
    vector_small_mask_y_to_uv,
};

fn fake_group_of_planes(blk_x: usize, blk_y: usize, vectors: &[(i32, i32)]) -> FakeGroupOfPlanes {
    assert_eq!(vectors.len(), blk_x * blk_y);

    let analysis_data = MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(blk_x * 8).unwrap(),
        height: NonZeroUsize::new(blk_y * 8).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(blk_x).unwrap(),
        blk_y: NonZeroUsize::new(blk_y).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 0,
        v_padding: 0,
    };

    let mut fake_gop = FakeGroupOfPlanes::new(&analysis_data);
    for (block, (x, y)) in &mut fake_gop.planes[0]
        .blocks
        .iter_mut()
        .zip(vectors.iter().copied())
    {
        block.vector = MotionVector { x, y, sad: 0 };
    }
    fake_gop.validity = true;
    fake_gop
}

fn analysis_data_for_geometry() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(17).unwrap(),
        height: NonZeroUsize::new(10).unwrap(),
        overlap_x: 2,
        overlap_y: 2,
        blk_x: NonZeroUsize::new(2).unwrap(),
        blk_y: NonZeroUsize::new(2).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(2).unwrap(),
        x_ratio_uv: NonZeroU8::new(2).unwrap(),
        h_padding: 0,
        v_padding: 0,
    }
}

#[test]
fn make_vector_small_masks_supports_padded_output() {
    let fake_gop = fake_group_of_planes(2, 1, &[(3, -2), (7, 5)]);
    let (vx, vy) = make_vector_small_masks(&fake_gop, 2, 1, 3, 2);
    assert_eq!(vx, vec![3, 7, 0, 0, 0, 0]);
    assert_eq!(vy, vec![-2, 5, 0, 0, 0, 0]);
}

#[test]
fn check_and_pad_small_vectors_matches_c_edge_clamps() {
    let mut vx = vec![1i16, -2, 9, 3, -4, 8];
    let mut vy = vec![5i16, 6, 7, -8, -9, 10];
    check_and_pad_small_vectors(&mut vx, &mut vy, 3, 2, 2, 1);
    assert_eq!(vx, vec![1, -2, -2, 1, -2, -2]);
    assert_eq!(vy, vec![5, 6, 6, 0, 0, 0]);
}

#[test]
fn vector_small_mask_y_to_uv_halves_when_ratio_is_two() {
    let y = vec![8i16, -6, 3, -1];
    assert_eq!(vector_small_mask_y_to_uv(&y, 2), vec![4, -3, 1, -1]);
}

#[test]
fn build_flow_vector_geometry_pads_overlap_grid() {
    let data = analysis_data_for_geometry();

    let geometry = build_flow_vector_geometry(&data, true, "FlowFPS").unwrap();

    assert_eq!(geometry.blk_x_padded.get(), 3);
    assert_eq!(geometry.blk_y_padded.get(), 2);
    assert_eq!(geometry.width_padded.get(), 20);
    assert_eq!(geometry.height_padded.get(), 14);
    assert_eq!(geometry.width_uv.get(), 8);
    assert_eq!(geometry.height_uv.get(), 5);
    assert_eq!(geometry.width_padded_uv.get(), 10);
    assert_eq!(geometry.height_padded_uv.get(), 7);
    assert_eq!(geometry.vector_pitch.get(), 32);
    assert_eq!(geometry.vector_pitch_uv.get(), 16);
    assert!(geometry.upsizer_uv.is_some());
}

#[test]
fn build_flow_vector_geometry_can_skip_chroma_upsizer() {
    let data = analysis_data_for_geometry();

    let geometry = build_flow_vector_geometry(&data, false, "Flow").unwrap();

    assert!(geometry.upsizer_uv.is_none());
}
