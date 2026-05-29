#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use super::SCDetection;

fn analysed_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
super_clip = core.zoomv.Super(clip)
vectors = core.zoomv.Analyse(super_clip)
clip.set_output(0)
vectors.set_output(1)
"#,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn sc_detection_uses_prev_prop_for_forward_vectors() {
    assert_eq!(super::scene_change_prop_name(false), "_SceneChangePrev");
}

#[test]
fn sc_detection_uses_next_prop_for_backward_vectors() {
    assert_eq!(super::scene_change_prop_name(true), "_SceneChangeNext");
}

#[test]
fn sc_detection_new_rejects_negative_thscd2() {
    let env = analysed_env().unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let result = SCDetection::new(clip, vectors, None, Some(-1));
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thscd2"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "SCDetection: thscd2 must be non-negative.");
}
