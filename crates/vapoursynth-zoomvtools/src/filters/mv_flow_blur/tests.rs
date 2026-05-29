#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    frame::FrameRef,
    prelude::Environment,
};

use super::FlowBlur;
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

#[test]
fn flow_blur_new_rejects_blur_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        Some(201.0),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range blur"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "FlowBlur: blur must be between 0 and 200 % (inclusive)."
    );
}

#[test]
fn flow_blur_new_rejects_prec_below_one() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        Some(0),
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for prec below one"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowBlur: prec must be at least 1.");
}

#[test]
fn flow_blur_new_rejects_negative_thscd1() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        Some(-1),
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thscd1"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowBlur: thscd1 must be non-negative.");
}

#[test]
fn flow_blur_new_rejects_negative_thscd2() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        None,
        Some(-1),
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thscd2"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowBlur: thscd2 must be non-negative.");
}

#[test]
fn flow_blur_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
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
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "FlowBlur: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

fn assert_frames_equal(src: &FrameRef<'_>, fallback: &FrameRef<'_>) {
    for plane in 0..3 {
        let src_plane = plane_with_padding::<u8>(src, plane).unwrap();
        let fallback_plane = plane_with_padding::<u8>(fallback, plane).unwrap();
        assert_eq!(src_plane, fallback_plane, "plane {plane} differed");
    }
}

#[test]
fn flow_blur_wrapper_returns_source_frame_when_vectors_are_unusable() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip_dark = core.std.BlankClip(width=64, height=64, format={format}, length=10, color=[0, 128, 128])
clip_bright = core.std.BlankClip(width=64, height=64, format={format}, length=10, color=[255, 128, 128])
clip = core.std.Splice([clip_dark, clip_bright], mismatch=False)
super_clip = core.zoomv.Super(clip)
mvbw = core.zoomv.Analyse(super_clip, isb=True, delta=1)
mvfw = core.zoomv.Analyse(super_clip, isb=False, delta=1)
flow_blur = core.zoomv.FlowBlur(clip, super_clip, mvbw, mvfw, thscd1=1, thscd2=1)

clip.set_output(0)
flow_blur.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (src_node, _) = env.get_output(0).unwrap();
    let (flow_blur_node, _) = env.get_output(1).unwrap();

    let src = src_node.get_frame(10).unwrap();
    let fallback = flow_blur_node.get_frame(10).unwrap();

    assert_frames_equal(&src, &fallback);
}
