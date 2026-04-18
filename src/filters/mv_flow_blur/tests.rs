#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use crate::params::Subpel;

use super::{FlowBlur, flow_blur_plane, vector_small_mask_y_to_uv};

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
        node.clone(),
        node.clone(),
        node,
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
        node.clone(),
        node.clone(),
        node,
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
fn flow_blur_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowBlur::new(
        api,
        core,
        node.clone(),
        node.clone(),
        node.clone(),
        node,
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

#[test]
fn vector_small_mask_y_to_uv_halves_when_ratio_is_two() {
    let y = vec![8i16, -6, 3, -1];
    let uv = vector_small_mask_y_to_uv(&y, 2);
    assert_eq!(uv, vec![4, -3, 1, -1]);
}

#[test]
fn flow_blur_plane_averages_forward_and_backward_samples() {
    let mut dst = vec![0u8; 1];
    let reference = vec![10u8, 20, 40];
    let vx_full_b = vec![-1i16];
    let vx_full_f = vec![1i16];
    let vy_full_b = vec![0i16];
    let vy_full_f = vec![0i16];

    flow_blur_plane(
        &mut dst,
        1,
        &reference,
        3,
        1,
        &vx_full_b,
        &vx_full_f,
        &vy_full_b,
        &vy_full_f,
        1,
        1,
        1,
        256,
        1,
        Subpel::Full,
    );

    assert_eq!(dst, vec![23]);
}
