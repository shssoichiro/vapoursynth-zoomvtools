#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    prelude::Environment,
    video_info::Framerate,
};

use super::FlowFPS;

fn blank_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
clip.set_output()
"#,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn flow_fps_new_rejects_mask_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowFPS::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        Some(3),
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range mask"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowFPS: mask must be 0, 1, or 2.");
}

#[test]
fn flow_fps_new_rejects_non_positive_ml() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowFPS::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        None,
        Some(0.0),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for non-positive ml"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowFPS: ml must be greater than 0.");
}

#[test]
fn flow_fps_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowFPS::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "FlowFPS: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn resolve_target_fps_doubles_source_when_num_or_den_is_zero() {
    let source = Framerate {
        numerator: 24_000,
        denominator: 1_001,
    };

    assert_eq!(
        super::resolve_target_fps(source, 0, 1).unwrap(),
        (48_000, 1_001)
    );
    assert_eq!(
        super::resolve_target_fps(source, 25, 0).unwrap(),
        (48_000, 1_001)
    );
}

#[test]
fn output_num_frames_matches_c_formula() {
    assert_eq!(super::output_num_frames(10, 1, 2), 19);
    assert_eq!(super::output_num_frames(10, 1_001, 1_000), 9);
}

#[test]
fn flow_fps_frame_window_matches_c_rounding() {
    let window = super::frame_window(3, 1, 2, 1);

    assert_eq!(window.nleft, 1);
    assert_eq!(window.nright, 2);
    assert_eq!(window.time256, 128);
}

#[test]
fn flow_fps_frame_window_scales_fraction_for_delta_gt_one() {
    let window = super::frame_window(1, 2, 3, 2);

    assert_eq!(window.nleft, 0);
    assert_eq!(window.nright, 2);
    assert_eq!(window.time256, 85);
}

#[test]
fn flow_fps_new_requires_vector_metadata_after_super_props() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
super_clip = core.std.SetFrameProps(
    clip,
    Super_height=240,
    Super_hpad=16,
    Super_vpad=16,
    Super_pel=1,
)
clip.set_output(0)
super_clip.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowFPS::new(
        api,
        core,
        clip.clone(),
        &super_clip,
        clip.clone(),
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without vector metadata"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "The requested key wasn't found in the map");
}
