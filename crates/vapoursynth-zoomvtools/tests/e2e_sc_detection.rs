#![allow(missing_docs)]
#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result, bail};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_sc_detection_comparison_script,
    },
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

fn assert_sc_detection_frame_matches(
    c_frame: &FrameRef,
    r_frame: &FrameRef,
    format: &str,
    context: &str,
) -> Result<()> {
    let config = ComparisonConfig::default();

    if format.ends_with("P8") {
        assert_frames_match::<u8>(c_frame, r_frame, &config, context)
    } else {
        assert_frames_match::<u16>(c_frame, r_frame, &config, context)
    }
}

fn assert_scene_change_property(
    c_frame: &FrameRef,
    r_frame: &FrameRef,
    expected_key: &str,
    context: &str,
) -> Result<()> {
    let opposite_key = if expected_key == "_SceneChangePrev" {
        "_SceneChangeNext"
    } else {
        "_SceneChangePrev"
    };

    let c_props = c_frame.props();
    let r_props = r_frame.props();
    let c_keys: Vec<_> = c_props.keys().collect();
    let r_keys: Vec<_> = r_props.keys().collect();

    if !c_keys.contains(&expected_key) {
        bail!("{context}: C frame missing {expected_key}");
    }
    if !r_keys.contains(&expected_key) {
        bail!("{context}: Rust frame missing {expected_key}");
    }
    if c_keys.contains(&opposite_key) {
        bail!("{context}: C frame unexpectedly exposed {opposite_key}");
    }
    if r_keys.contains(&opposite_key) {
        bail!("{context}: Rust frame unexpectedly exposed {opposite_key}");
    }

    let c_val = c_props.get_int(expected_key)?;
    let r_val = r_props.get_int(expected_key)?;
    if c_val != r_val {
        bail!("{context}: {expected_key} mismatch: C={c_val}, Rust={r_val}");
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_sc_detection_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_sc_detection_comparison_script(
        &clip_config,
        &FilterParams::default(),
        &FilterParams::default(),
        &FilterParams::default(),
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_sc_detection_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("SCDetection default frame {n}"),
        )?;
        assert_scene_change_property(
            &c_frame,
            &r_frame,
            "_SceneChangePrev",
            &format!("SCDetection default frame {n}"),
        )?;
        compare_frame_properties(&c_frame, &r_frame, &[])?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_sc_detection_backward_vectors_use_next_property(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_sc_detection_comparison_script(
        &clip_config,
        &FilterParams::default(),
        &FilterParams {
            isb: Some(1),
            ..Default::default()
        },
        &FilterParams::default(),
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_sc_detection_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("SCDetection backward frame {n}"),
        )?;
        assert_scene_change_property(
            &c_frame,
            &r_frame,
            "_SceneChangeNext",
            &format!("SCDetection backward frame {n}"),
        )?;
        compare_frame_properties(&c_frame, &r_frame, &[])?;
    }

    Ok(())
}

#[test]
fn test_sc_detection_scene_change_thresholds() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";

    for (thscd1, thscd2) in [(200, 80), (800, 200)] {
        let clip_config = moving_box_clip(format);
        let script = generate_sc_detection_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                thscd1: Some(thscd1),
                thscd2: Some(thscd2),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with thscd1={thscd1}, thscd2={thscd2}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_sc_detection_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("SCDetection thscd1={thscd1},thscd2={thscd2} frame {frame_index}"),
        )?;
        assert_scene_change_property(
            &c_frame,
            &r_frame,
            "_SceneChangePrev",
            &format!("SCDetection thscd1={thscd1},thscd2={thscd2} frame {frame_index}"),
        )?;
    }

    Ok(())
}
