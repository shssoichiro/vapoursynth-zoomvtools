#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    frame::FrameRef,
    prelude::Environment,
};

use super::Flow;
use crate::util::plane_with_padding;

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

fn assert_frames_equal(src: &FrameRef<'_>, fallback: &FrameRef<'_>) {
    for plane in 0..3 {
        let src_plane = plane_with_padding::<u8>(src, plane).unwrap();
        let fallback_plane = plane_with_padding::<u8>(fallback, plane).unwrap();
        assert_eq!(src_plane, fallback_plane, "plane {plane} differed");
    }
}

#[test]
fn flow_new_rejects_time_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = Flow::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        Some(101.0),
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range time"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Flow: time must be between 0.0 and 100.0 (inclusive).");
}

#[test]
fn flow_new_rejects_invalid_mode() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = Flow::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        None,
        Some(2),
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for invalid mode"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Flow: mode must be 0 or 1.");
}

#[test]
fn flow_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = Flow::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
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
        "Flow: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn flow_wrapper_returns_source_frame_when_vectors_are_unusable() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip_dark = core.std.BlankClip(width=64, height=64, format={format}, length=10, color=[0, 128, 128])
clip_bright = core.std.BlankClip(width=64, height=64, format={format}, length=10, color=[255, 128, 128])
clip = core.std.Splice([clip_dark, clip_bright], mismatch=False)
super_clip = core.zoomv.Super(clip)
vectors = core.zoomv.Analyse(super_clip, delta=1)
flow = core.zoomv.Flow(clip, super_clip, vectors, thscd1=1, thscd2=1)

clip.set_output(0)
flow.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (src_node, _) = env.get_output(0).unwrap();
    let (flow_node, _) = env.get_output(1).unwrap();

    let src = src_node.get_frame(10).unwrap();
    let fallback = flow_node.get_frame(10).unwrap();

    assert_frames_equal(&src, &fallback);
}
