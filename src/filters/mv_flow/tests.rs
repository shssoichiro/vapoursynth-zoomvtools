#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::{Context, Result};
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

    Ok(Environment::from_script(&script).context(
        "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
    )?)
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
