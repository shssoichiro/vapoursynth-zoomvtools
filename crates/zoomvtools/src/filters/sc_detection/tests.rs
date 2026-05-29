#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    params::{MotionFlags, Subpel},
};

use super::SCDetection;

fn analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Half,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(16).unwrap(),
        height: NonZeroUsize::new(16).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(2).unwrap(),
        blk_y: NonZeroUsize::new(2).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 8,
        v_padding: 8,
    }
}

#[test]
fn sc_detection_reports_no_scene_change_for_usable_vectors_without_vapoursynth_types() {
    let detector = SCDetection::new(analysis_data(), None, None).unwrap();
    let mut vectors = FakeGroupOfPlanes::new(&analysis_data());
    vectors.set_validity(true);

    assert!(!detector.scene_change(&vectors));
}

#[test]
fn sc_detection_reports_scene_change_for_unusable_vectors_without_vapoursynth_types() {
    let detector = SCDetection::new(analysis_data(), None, None).unwrap();
    let mut vectors = FakeGroupOfPlanes::new(&analysis_data());
    vectors.set_validity(false);

    assert!(detector.scene_change(&vectors));
}
