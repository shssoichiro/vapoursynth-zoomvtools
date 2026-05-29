#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    filters::{
        MVAnalysisData,
        validation_common::{
            SuperClipProps, validate_non_negative_scene_thresholds, validate_vector_pair,
            validate_vector_super_geometry,
        },
    },
    params::{MVPlaneSet, MotionFlags, Subpel},
};

fn analysis_data(delta_frame: isize, is_backward: bool) -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame,
        is_backward,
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
        h_padding: 0,
        v_padding: 0,
    }
}

#[test]
fn validate_vector_pair_rejects_absolute_refs() {
    let mvbw = analysis_data(0, true);
    let mvfw = analysis_data(1, false);
    let mut thscd1 = 400;
    let mut thscd2 = 130;

    let err = validate_vector_pair(&mvbw, &mvfw, &mut thscd1, &mut thscd2, "FlowInter")
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "FlowInter: cannot use motion vectors with absolute frame references."
    );
}

#[test]
fn validate_vector_pair_requires_backward_forward_order() {
    let mvbw = analysis_data(1, false);
    let mvfw = analysis_data(1, true);
    let mut thscd1 = 400;
    let mut thscd2 = 130;

    let err = validate_vector_pair(&mvbw, &mvfw, &mut thscd1, &mut thscd2, "BlockFPS")
        .unwrap_err()
        .to_string();

    assert_eq!(err, "BlockFPS: mvbw must be generated with isb=True.");
}

#[test]
fn validate_non_negative_scene_thresholds_rejects_negative_values() {
    let thscd1_err =
        validate_non_negative_scene_thresholds(Some(-1), None, "FlowBlur").unwrap_err();
    let thscd2_err =
        validate_non_negative_scene_thresholds(None, Some(-1), "FlowBlur").unwrap_err();

    assert_eq!(
        thscd1_err.to_string(),
        "FlowBlur: thscd1 must be non-negative."
    );
    assert_eq!(
        thscd2_err.to_string(),
        "FlowBlur: thscd2 must be non-negative."
    );
}

#[test]
fn validate_vector_super_geometry_checks_source_and_super_sizes() {
    let props = SuperClipProps {
        height: NonZeroUsize::new(16).unwrap(),
        hpad: 4,
        vpad: 2,
        pel: Subpel::Full,
        mode_yuv: MVPlaneSet::YUVPLANES,
        levels: 1,
    };
    let data = analysis_data(1, true);

    let err = validate_vector_super_geometry(&data, &props, 24, Some((17, 16)), "Flow")
        .unwrap_err()
        .to_string();

    assert_eq!(err, "Flow: wrong source or super clip frame size.");
}
