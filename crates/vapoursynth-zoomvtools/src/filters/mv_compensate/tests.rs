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

    let err = match Compensate::new(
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
    ) {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err,
    };

    assert_eq!(
        err.to_string(),
        "Compensate: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}
