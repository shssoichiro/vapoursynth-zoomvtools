#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use super::Flow;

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
fn flow_new_rejects_time_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = Flow::new(
        api,
        core,
        node.clone(),
        node.clone(),
        node,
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
        node.clone(),
        node,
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
        node.clone(),
        node,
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
fn check_and_pad_small_vectors_clones_right_and_bottom_edges() {
    let mut vx = vec![1i16, -2, 9, 3, -4, 8];
    let mut vy = vec![5i16, 6, 7, -8, -9, 10];

    super::check_and_pad_small_vectors(&mut vx, &mut vy, 3, 2, 2, 1);

    assert_eq!(vx, vec![1, -2, -2, 1, -2, -2]);
    assert_eq!(vy, vec![5, 6, 6, 0, 0, 0]);
}

#[test]
fn vector_small_mask_y_to_uv_halves_when_ratio_is_two() {
    let y = vec![8i16, -6, 3, -1];
    let uv = super::vector_small_mask_y_to_uv(&y, 2);
    assert_eq!(uv, vec![4, -3, 1, -1]);
}

#[test]
fn vector_small_mask_y_to_uv_keeps_values_when_ratio_is_one() {
    let y = vec![8i16, -6, 3, -1];
    let uv = super::vector_small_mask_y_to_uv(&y, 1);
    assert_eq!(uv, y);
}
