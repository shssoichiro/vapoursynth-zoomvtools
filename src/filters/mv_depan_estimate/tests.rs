#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use super::DepanEstimate;

/// Build minimal synthetic environment with single YUV420P8 clip
/// requested dimensions.
fn create_env(
    width: usize,
    height: usize,
    length: usize,
    format: PresetFormat,
) -> Result<Environment> {
    let format_id = i32::from(FormatID::from(format));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width={width}, height={height}, format={format_id}, length={length})
clip.set_output(0)
"#,
        width = width,
        height = height,
        length = length,
        format_id = format_id,
    );

    Ok(Environment::from_script(&script)?)
}

fn make(
    clip: vapoursynth::node::Node<'_>,
    trust: Option<f64>,
    winx: Option<i64>,
    winy: Option<i64>,
    wleft: Option<i64>,
    wtop: Option<i64>,
    dxmax: Option<i64>,
    dymax: Option<i64>,
    zoommax: Option<f64>,
    stab: Option<f64>,
    pixaspect: Option<f64>,
    info: Option<i64>,
    show: Option<i64>,
    fields: Option<i64>,
    tff: Option<i64>,
) -> Result<DepanEstimate<'_>> {
    DepanEstimate::new(
        clip, trust, winx, winy, wleft, wtop, dxmax, dymax, zoommax, stab, pixaspect, info, show,
        fields, tff,
    )
}

#[test]
fn new_defaults_match_c_create_defaults() {
    let env = create_env(320, 240, 10, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();

    let filter = make(
        clip, None, None, None, None, None, None, None, None, None, None, None, None, None, None,
    )
    .unwrap();

    // Defaults from MVDepan.cpp:1279-1322.
    assert_eq!(filter.trust_limit, 4.0);
    assert_eq!(filter.zoommax, 1.0);
    assert_eq!(filter.stab, 1.0);
    assert_eq!(filter.pixaspect, 1.0);
    assert!(!filter.show_info);
    assert!(!filter.show);
    assert!(!filter.fields);
    assert_eq!(filter.tff, None);

    // Auto sizing for 320x240 YUV420P8 clip.
    assert_eq!(filter.winx.get(), 256);
    assert_eq!(filter.winy.get(), 128);
    assert_eq!(filter.wleft, 32);
    assert_eq!(filter.wtop, 56);
    assert_eq!(filter.dxmax, filter.winx.get() / 4);
    assert_eq!(filter.dymax, filter.winy.get() / 4);
    assert_eq!(filter.pixel_max, 255);
    assert_eq!(filter.fftsize.get(), 128 * (256 / 2 + 1));
}

#[test]
fn new_rejects_negative_trust() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        Some(-0.1),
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
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected failure for trust < 0.0"),
        Err(e) => e.to_string(),
    };
    assert_eq!(
        err,
        "DepanEstimate: trust must be between 0.0 and 100.0 (inclusive)."
    );
}

#[test]
fn new_rejects_trust_over_100() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        Some(100.01),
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
        None,
        None,
    );
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: trust must be between 0.0 and 100.0 (inclusive)."
    );
}

#[test]
fn new_rejects_non_positive_pixaspect() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(0.0),
        None,
        None,
        None,
        None,
    );
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: pixaspect must be positive."
    );
}

#[test]
fn new_rejects_winx_greater_than_width_minus_wleft() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        None,
        Some(400),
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
        None,
    );
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: winx must not be greater than width-wleft."
    );
}

#[test]
fn new_rejects_winy_greater_than_height_minus_wtop() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        None,
        None,
        Some(300),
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
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: winy must not be greater than height-wtop."
    );
}

#[test]
fn new_rejects_dxmax_ge_winx_over_two() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        None,
        None,
        None,
        None,
        None,
        Some(128),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: dxmax must be less than winx/2."
    );
}

#[test]
fn new_rejects_dymax_ge_winy_over_two() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let result = make(
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(64),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    assert_eq!(
        result.err().unwrap().to_string(),
        "DepanEstimate: dymax must be less than winy/2."
    );
}

#[test]
fn new_zoommax_splits_winx_and_centers_wleft() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let filter = make(
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(1.5),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(filter.winx.get(), 128);
    assert_eq!(filter.wleft, 16);
}

#[test]
fn new_explicit_winx_winy_survive_overrides() {
    let env = create_env(320, 240, 1, PresetFormat::YUV420P8).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let filter = make(
        clip,
        None,
        Some(64),
        Some(32),
        Some(0),
        Some(0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(filter.winx.get(), 64);
    assert_eq!(filter.winy.get(), 32);
    assert_eq!(filter.wleft, 0);
    assert_eq!(filter.wtop, 0);
}
