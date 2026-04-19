#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result, bail};
use vapoursynth::prelude::Environment;

use crate::common::script_gen::{
    ClipContentType, FilterParams, TestClipConfig, generate_sc_detection_comparison_script,
};

fn moving_box_clip(format: &'static str) -> TestClipConfig {
    TestClipConfig {
        width: 320,
        height: 240,
        format,
        length: 20,
        content_type: ClipContentType::MovingBox {
            speed_x: 2,
            speed_y: 1,
        },
    }
}

fn generate_rust_sc_detection_constructor_script(
    clip_config: &TestClipConfig,
    sc_detection_params: &FilterParams,
) -> String {
    let sc_detection_kwargs = if !sc_detection_params.to_sc_detection_kwargs().is_empty() {
        format!(", {}", sc_detection_params.to_sc_detection_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
r_super = core.zoomv.Super(clip)
r_vectors = core.zoomv.Analyse(r_super)
r_sc_detection = core.zoomv.SCDetection(clip, r_vectors{sc_detection_kwargs})
r_sc_detection.set_output(0)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        sc_detection_kwargs = sc_detection_kwargs,
    )
}

#[test]
fn test_sc_detection_constructor_accepts_default_params() -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip("vs.YUV420P8");
    let script = generate_sc_detection_comparison_script(
        &clip_config,
        &FilterParams::default(),
        &FilterParams::default(),
        &FilterParams::default(),
    );

    Environment::from_script(&script)
        .context("SCDetection constructor should succeed with default parameters")?;

    Ok(())
}

#[test]
fn test_sc_detection_constructor_rejects_oversized_thscd1() -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip("vs.YUV420P8");
    let script = generate_rust_sc_detection_constructor_script(
        &clip_config,
        &FilterParams {
            thscd1: Some(16_321),
            ..Default::default()
        },
    );

    match Environment::from_script(&script) {
        Ok(_) => bail!("SCDetection constructor unexpectedly accepted thscd1=16321"),
        Err(_) => {}
    }

    Ok(())
}
