#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

fn wrapper_super_env() -> anyhow::Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=48, format={format}, length=1)
super_clip = core.zoomv.Super(clip, hpad=8, vpad=4, pel=2, levels=3, chroma=1, sharp=1, rfilter=1)
super_clip.set_output()
"#,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn super_wrapper_emits_first_frame_metadata_props() {
    let env = wrapper_super_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let frame = node.get_frame(0).unwrap();
    let props = frame.props();

    assert_eq!(props.get_int("Super_height").unwrap(), 48);
    assert_eq!(props.get_int("Super_hpad").unwrap(), 8);
    assert_eq!(props.get_int("Super_vpad").unwrap(), 4);
    assert_eq!(props.get_int("Super_pel").unwrap(), 2);
    assert_eq!(props.get_int("Super_modeyuv").unwrap(), 7);
    assert_eq!(props.get_int("Super_levels").unwrap(), 3);
}
