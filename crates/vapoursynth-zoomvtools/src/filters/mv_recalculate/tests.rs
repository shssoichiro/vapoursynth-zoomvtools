#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};
use zoomvtools::{
    analysis::{MVAnalysisData, PROP_MVANALYSISDATA, PROP_VECTORS},
    filters::recalculate::RecalculateResult,
    params::{MotionFlags, Subpel},
    plane_of_blocks::MvsOutput,
};

fn prop_round_trip_env() -> Environment {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=1)
clip = core.std.SetFrameProps(clip, _Field=1)
clip.set_output()
"#,
    );

    Environment::from_script(&script).unwrap()
}

fn sample_analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Half,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::USE_CHROMA_MOTION,
        width: NonZeroUsize::new(32).unwrap(),
        height: NonZeroUsize::new(32).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(4).unwrap(),
        blk_y: NonZeroUsize::new(4).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(2).unwrap(),
        x_ratio_uv: NonZeroU8::new(2).unwrap(),
        h_padding: 16,
        v_padding: 16,
    }
}

fn field_env(with_field: bool) -> Environment {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let set_props = if with_field {
        "clip = core.std.SetFrameProps(clip, _Field=1)"
    } else {
        ""
    };
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=1)
{set_props}
clip.set_output()
"#,
    );

    Environment::from_script(&script).unwrap()
}

#[test]
fn recalculate_output_frame_preserves_source_props_and_vector_payloads() {
    let env = prop_round_trip_env();
    let core = env.get_core().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let src = node.get_frame(0).unwrap();
    let output = RecalculateResult {
        analysis_data: sample_analysis_data(),
        vectors: MvsOutput {
            validity: true,
            block_data: vec![1, 2, 3, 4].into_boxed_slice(),
        },
    };

    let frame = super::build_recalculate_output_frame(core, &src, &output).unwrap();
    let props = frame.props();

    assert_eq!(props.get_int("_Field").unwrap(), 1);
    assert_eq!(
        props.get_data(PROP_MVANALYSISDATA).unwrap(),
        output.analysis_data.bytes()
    );
    assert_eq!(
        props.get_data(PROP_VECTORS).unwrap(),
        &*output.vectors.block_data
    );
}

#[test]
fn read_top_field_uses_tff_for_source_and_reference_frames() {
    let env = field_env(false);
    let (node, _) = env.get_output(0).unwrap();
    let frame = node.get_frame(0).unwrap();

    let src = super::read_top_field(&frame, true, Some(true), 1, false, "missing").unwrap();
    let reference = super::read_top_field(&frame, true, Some(true), 1, true, "missing").unwrap();

    assert!(src);
    assert!(!reference);
}

#[test]
fn read_top_field_requires_field_when_fields_enabled_and_tff_missing() {
    let env = field_env(false);
    let (node, _) = env.get_output(0).unwrap();
    let frame = node.get_frame(0).unwrap();

    let err = super::read_top_field(
        &frame,
        true,
        None,
        0,
        false,
        "Recalculate: _Field property not found in input frame. Therefore, you must pass 'tff' argument.",
    )
    .unwrap_err();

    assert_eq!(
        err.to_string(),
        "Recalculate: _Field property not found in input frame. Therefore, you must pass 'tff' argument."
    );
}
