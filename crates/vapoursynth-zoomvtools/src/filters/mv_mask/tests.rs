#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{ColorFamily, FormatID, PresetFormat},
    prelude::Environment,
};

use super::Mask;
use crate::tests::create_test_env;

fn analysed_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=48, format={format}, length=4)
super_clip = core.zoomv.Super(clip)
vectors = core.zoomv.Analyse(super_clip)
clip.set_output(0)
vectors.set_output(1)
"#,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn mask_gray_input_adapts_output_shape_to_yuv444() {
    let env = create_test_env(64, 48, PresetFormat::Gray8, 1).unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();

    let (info, source_plane_count) = super::adapt_output_info(core, node.info()).unwrap();

    assert_eq!(source_plane_count, 1);
    assert_eq!(info.format.color_family(), ColorFamily::YUV);
    assert_eq!(info.format.plane_count(), 3);
    assert_eq!(info.resolution, node.info().resolution);
}

#[test]
fn mask_new_rejects_non_positive_ml() {
    let env = analysed_env().unwrap();
    let core = env.get_core().unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let result = Mask::new(
        core,
        clip,
        vectors,
        Some(0.0),
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for non-positive ml"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Mask: ml must be greater than 0.");
}
