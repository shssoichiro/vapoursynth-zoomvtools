#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    params::{MotionFlags, Subpel},
};

use super::FakeGroupOfPlanes;

fn analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Half,
        level_count: 2,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(32).unwrap(),
        height: NonZeroUsize::new(32).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(4).unwrap(),
        blk_y: NonZeroUsize::new(4).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 8,
        v_padding: 8,
    }
}

#[test]
fn update_rejects_incomplete_group_header_without_panicking() {
    let mut decoded = FakeGroupOfPlanes::new(&analysis_data());
    assert!(decoded.update(&[]).is_err());
    assert!(!decoded.is_valid());
}
