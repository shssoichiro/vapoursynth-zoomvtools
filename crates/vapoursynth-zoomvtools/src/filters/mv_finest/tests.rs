#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::{Environment, Property},
};

use super::Finest;

#[test]
fn finest_wrapper_uses_super_props_for_output_resolution() {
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
finest = core.zoomv.Finest(clip)
finest.set_output()
"#
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let info = node.info();
    let resolution = match info.resolution {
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
    let env = Environment::from_script(&script).unwrap();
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
