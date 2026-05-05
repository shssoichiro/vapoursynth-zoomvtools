#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::{Context, Result};
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
    video_info::Framerate,
};

use super::BlockFPS;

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
fn block_fps_new_rejects_mode_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = BlockFPS::new(
        node.clone(),
        node.clone(),
        node.clone(),
        node,
        None,
        None,
        Some(9),
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range mode"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "BlockFPS: mode must be between 0 and 8 (inclusive).");
}

#[test]
fn block_fps_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = BlockFPS::new(
        node.clone(),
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
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "BlockFPS: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn block_fps_new_requires_vector_metadata_after_super_props() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
super_clip = core.std.SetFrameProps(
    clip,
    Super_height=240,
    Super_hpad=16,
    Super_vpad=16,
    Super_pel=1,
    Super_modeyuv=7,
    Super_levels=1,
)
clip.set_output(0)
super_clip.set_output(1)
"#,
    );
    let env = Environment::from_script(&script)
        .context(
            "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
        )
        .unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();

    let result = BlockFPS::new(
        clip.clone(),
        super_clip,
        clip.clone(),
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without vector metadata"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "The requested key wasn't found in the map");
}

#[test]
fn mult_masks_matches_c_product_div_255() {
    let forward = vec![255u8, 128, 64, 0];
    let backward = vec![255u8, 64, 255, 200];
    let mut output = vec![0u8; 4];

    super::mult_masks(&forward, &backward, &mut output, 2, 2);

    assert_eq!(output, vec![255, 32, 64, 0]);
}

#[test]
fn result_block_mode_zero_averages_motion_compensated_inputs() {
    let mut dst = vec![0u8; 4];
    let mcb = vec![20u8; 4];
    let mcf = vec![60u8; 4];
    let ref_plane = vec![0u8; 4];
    let src_plane = vec![0u8; 4];
    let mask_b = vec![0u8; 4];
    let mask_f = vec![0u8; 4];
    let mask_occ = vec![0u8; 4];

    super::result_block(
        &mut dst, 2, &mcb, 2, &mcf, 2, &ref_plane, 2, &src_plane, 2, &mask_b, 2, &mask_f,
        &mask_occ, 2, 2, 128, 0, 8,
    );

    assert_eq!(dst, vec![40, 40, 40, 40]);
}

#[test]
fn result_block_mode_four_prefers_temporal_average_when_occlusion_is_full() {
    let mut dst = vec![0u8; 4];
    let mcb = vec![10u8; 4];
    let mcf = vec![90u8; 4];
    let ref_plane = vec![20u8; 4];
    let src_plane = vec![60u8; 4];
    let mask_b = vec![0u8; 4];
    let mask_f = vec![0u8; 4];
    let occ = vec![255u8; 4];

    super::result_block(
        &mut dst, 2, &mcb, 2, &mcf, 2, &ref_plane, 2, &src_plane, 2, &mask_b, 2, &mask_f, &occ, 2,
        2, 128, 4, 8,
    );

    assert_eq!(dst, vec![40, 40, 40, 40]);
}

#[test]
fn result_block_mode_five_outputs_occlusion_mask() {
    let mut dst = vec![0u16; 4];
    let mc = vec![0u16; 4];
    let src = vec![0u16; 4];
    let mask = vec![5u8, 20, 100, 255];

    super::result_block(
        &mut dst, 2, &mc, 2, &mc, 2, &src, 2, &src, 2, &mask, 2, &mask, &mask, 2, 2, 128, 5, 16,
    );

    assert_eq!(dst, vec![1280, 5120, 25600, 65280]);
}
