#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use vapoursynth::{prelude::Property, video_info::Framerate};

use crate::{
    filters::MVAnalysisData,
    params::{MotionFlags, Subpel},
};

use super::{
    output_duration, resolve_flow_fps_output_timing, resolve_output_timing,
    validate_fps_vector_pair,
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
fn validate_fps_vector_pair_rejects_absolute_refs() {
    let mvbw = analysis_data(0, true);
    let mvfw = analysis_data(1, false);
    let mut thscd1 = 400;
    let mut thscd2 = 130;

    let err = validate_fps_vector_pair(&mvbw, &mvfw, &mut thscd1, &mut thscd2, "FlowFPS")
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "FlowFPS: cannot use motion vectors with absolute frame references."
    );
}

#[test]
fn validate_fps_vector_pair_requires_matching_delta() {
    let mvbw = analysis_data(1, true);
    let mvfw = analysis_data(2, false);
    let mut thscd1 = 400;
    let mut thscd2 = 130;

    let err = validate_fps_vector_pair(&mvbw, &mvfw, &mut thscd1, &mut thscd2, "BlockFPS")
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "BlockFPS: mvbw and mvfw must be generated with the same delta."
    );
}

#[test]
fn validate_fps_vector_pair_requires_backward_forward_order() {
    let mvbw = analysis_data(1, false);
    let mvfw = analysis_data(1, true);
    let mut thscd1 = 400;
    let mut thscd2 = 130;

    let err = validate_fps_vector_pair(&mvbw, &mvfw, &mut thscd1, &mut thscd2, "BlockFPS")
        .unwrap_err()
        .to_string();

    assert_eq!(err, "BlockFPS: mvbw must be generated with isb=True.");
}

#[test]
fn resolve_output_timing_matches_existing_ratio_math() {
    let timing = resolve_output_timing(
        Framerate {
            numerator: 24_000,
            denominator: 1_001,
        },
        10,
        48_000,
        1_001,
        "FlowFPS",
    )
    .unwrap();

    assert_eq!(
        timing.framerate,
        Framerate {
            numerator: 48_000,
            denominator: 1_001,
        }
    );
    assert_eq!(timing.num_frames, 19);
    assert_eq!(timing.fa, 1);
    assert_eq!(timing.fb, 2);
}

#[test]
fn resolve_flow_fps_output_timing_matches_c_frame_count_formula() {
    let timing = resolve_flow_fps_output_timing(
        Framerate {
            numerator: 24,
            denominator: 1,
        },
        20,
        48,
        1,
        "FlowFPS",
    )
    .unwrap();

    assert_eq!(
        timing.framerate,
        Framerate {
            numerator: 48,
            denominator: 1,
        }
    );
    assert_eq!(timing.num_frames, 40);
    assert_eq!(timing.fa, 1);
    assert_eq!(timing.fb, 2);
}

#[test]
fn output_duration_swaps_output_framerate() {
    let duration = output_duration(
        Property::Constant(Framerate {
            numerator: 48_000,
            denominator: 1_001,
        }),
        "FlowFPS",
    )
    .unwrap();

    assert_eq!(duration, (1_001, 48_000));
}

#[test]
fn output_duration_rejects_variable_framerate() {
    let err = output_duration(Property::Variable, "BlockFPS")
        .unwrap_err()
        .to_string();

    assert_eq!(err, "BlockFPS: output framerate must be constant");
}
