#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::{Context, Result};
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::{Environment, Property},
};

use super::Finest;
use crate::params::{MVPlaneSet, Subpel};

fn create_test_env_with_super_props() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=672, height=2750, format={format}, length=10)
clip = core.std.SetFrameProps(
    clip,
    Super_height=480,
    Super_hpad=16,
    Super_vpad=16,
    Super_pel=2,
    Super_modeyuv=7,
    Super_levels=8
)
clip.set_output()
"#
    );

    Ok(Environment::from_script(&script).context(
        "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
    )?)
}

#[test]
fn finest_new_success() {
    let env = create_test_env_with_super_props().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let finest = Finest::new(node.clone()).unwrap();
    assert_eq!(finest.width.get(), 640);
    assert_eq!(finest.height.get(), 480);
    assert_eq!(finest.super_hpad, 16);
    assert_eq!(finest.super_vpad, 16);
    assert_eq!(finest.super_pel, Subpel::Half);
    assert_eq!(finest.super_mode_yuv, MVPlaneSet::from_bits(7).unwrap());
    assert_eq!(finest.super_levels, 8);
    assert_eq!(finest.x_ratio_uv.get(), 2);
    assert_eq!(finest.y_ratio_uv.get(), 2);
    assert_eq!(finest.super_clip.info().format, node.info().format);

    let resolution = match finest.info.resolution {
        Property::Constant(resolution) => resolution,
        Property::Variable => panic!("expected constant resolution"),
    };
    assert_eq!(resolution.width, 1344);
    assert_eq!(resolution.height, 1024);
}

#[test]
fn finest_new_missing_super_props_fails() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=672, height=2750, format={format}, length=10)
clip.set_output()
"#
    );
    let env = Environment::from_script(&script)
        .context(
            "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
        )
        .unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let err = match Finest::new(node.clone()) {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };
    assert_eq!(
        err,
        "Finest: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}
