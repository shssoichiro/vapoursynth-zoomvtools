#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use super::Compensate;

fn blank_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
clip.set_output()
"#,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn compensate_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let Err(err) = Compensate::new(
        node.clone(),
        node.clone(),
        node,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ) else {
        panic!("expected constructor to fail without super props");
    };

    assert_eq!(
        err.to_string(),
        "Compensate: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn compensate_new_rejects_negative_thsad() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = Compensate::new(
        node.clone(),
        node.clone(),
        node,
        None,
        Some(-1),
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thsad"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Compensate: thsad must be non-negative.");
}
