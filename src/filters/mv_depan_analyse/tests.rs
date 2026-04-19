#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use super::DepanAnalyse;
use crate::params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2};

fn create_env(
    clip_length: usize,
    vector_length: usize,
    mask_length: usize,
    mask_format: PresetFormat,
    delta_frame: i32,
) -> Result<Environment> {
    let clip_format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let mask_format = i32::from(FormatID::from(mask_format));
    let script = format!(
        r#"
import struct
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width=320, height=240, format={clip_format}, length={clip_length})
vectors = core.std.BlankClip(width=320, height=240, format={clip_format}, length={vector_length})
mask = core.std.BlankClip(width=320, height=240, format={mask_format}, length={mask_length})

def add_analysis(n, f):
    fout = f.copy()
    fout.props["MVTools_MVAnalysisData"] = struct.pack(
        "<18i",
        8, 8, 1, 1, {delta_frame}, 0, 0, 320, 240, 0, 0, 40, 30, 8, 2, 2, 0, 0,
    )
    return fout

vectors = core.std.ModifyFrame(clip=vectors, clips=vectors, selector=add_analysis)

clip.set_output(0)
vectors.set_output(1)
mask.set_output(2)
"#,
        clip_format = clip_format,
        clip_length = clip_length,
        vector_length = vector_length,
        mask_format = mask_format,
        mask_length = mask_length,
        delta_frame = delta_frame,
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn depan_analyse_new_defaults_match_c_create_defaults() {
    let env = create_env(10, 10, 10, PresetFormat::Gray8, 1).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let filter = DepanAnalyse::new(
        clip, vectors, None, None, None, None, None, None, None, None, None, None, None, None,
    )
    .unwrap();

    assert!(filter.zoom);
    assert!(filter.rot);
    assert_eq!(filter.pixaspect, 1.0);
    assert_eq!(filter.error, 15.0);
    assert!(!filter.show_info);
    assert_eq!(filter.wrong, 10.0);
    assert_eq!(filter.zerow, 0.05);
    assert_eq!(filter.thscd1, MV_DEFAULT_SCD1);
    assert_eq!(filter.thscd2, MV_DEFAULT_SCD2 * 40 * 30 / 256);
    assert!(!filter.fields);
    assert_eq!(filter.tff, None);
    assert_eq!(filter.vectors_data.delta_frame, 1);
}

#[test]
fn depan_analyse_new_rejects_non_positive_pixaspect() {
    let env = create_env(10, 10, 10, PresetFormat::Gray8, 1).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let result = DepanAnalyse::new(
        clip,
        vectors,
        None,
        None,
        None,
        Some(0.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for non-positive pixaspect"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "DepanAnalyse: pixaspect must be positive.");
}

#[test]
fn depan_analyse_new_rejects_short_vector_clip() {
    let env = create_env(10, 9, 10, PresetFormat::Gray8, 1).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let result = DepanAnalyse::new(
        clip, vectors, None, None, None, None, None, None, None, None, None, None, None, None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for short vector clip"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "DepanAnalyse: vectors must have at least as many frames as clip."
    );
}

#[test]
fn depan_analyse_new_rejects_mask_over_8_bit() {
    let env = create_env(10, 10, 10, PresetFormat::Gray16, 1).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();
    let (mask, _) = env.get_output(2).unwrap();

    let result = DepanAnalyse::new(
        clip,
        vectors,
        Some(mask),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for >8-bit mask"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "DepanAnalyse: mask must have constant format, the same dimensions as clip, and no more than 8 bits per sample.",
    );
}

#[test]
fn depan_analyse_new_requires_delta_one_vectors() {
    let env = create_env(10, 10, 10, PresetFormat::Gray8, 2).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (vectors, _) = env.get_output(1).unwrap();

    let result = DepanAnalyse::new(
        clip, vectors, None, None, None, None, None, None, None, None, None, None, None, None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for delta != 1"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "DepanAnalyse: vectors clip must be created with delta=1."
    );
}

/// Smoke test: verifies that `get_frame` runs without panicking on a synthetic
/// identity clip.  The vectors clip carries no `MVTools_vectors` property (blank
/// clip), so `is_usable` returns false and the filter falls back to the
/// scene-change path, yielding `Depan_dx = 0.011` (deterministic non-zero
/// sentinel) and `Depan_rot = 0.0`.
///
/// This test is ignored because it requires the plugin to be installed via
/// `just install-debug` and `core.zoomvtools.DepanAnalyse` to be registered.
/// End-to-end coverage lives in `tests/e2e_depan_analyse.rs`.
#[test]
#[ignore = "requires installed plugin; see tests/e2e_depan_analyse.rs for end-to-end parity"]
fn depan_analyse_get_frame_scene_change_path_returns_sentinel() {
    // If this test is eventually enabled, wire up an Environment script that:
    // 1. Creates a blank YUV420P8 clip (1 frame, 320×240).
    // 2. Creates a vectors clip with MVTools_MVAnalysisData set via ModifyFrame
    //    and an empty MVTools_vectors property (so is_usable returns false).
    // 3. Calls core.zoomvtools.DepanAnalyse and reads frame 0 properties.
    // 4. Asserts Depan_dx == 0.011, Depan_dy == 0.0, Depan_rot == 0.0.
    let _ = create_env(1, 1, 1, PresetFormat::Gray8, 1).unwrap();
}
