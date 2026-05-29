#![allow(missing_docs)]
#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{ClipContentType, FilterParams, TestClipConfig, generate_mask_comparison_script},
};

fn assert_mask_frame_matches(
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

#[test]
fn test_mask_default_params() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let clip_config = TestClipConfig {
        width: 320,
        height: 240,
        format,
        length: 20,
        content_type: ClipContentType::MovingBox {
            speed_x: 2,
            speed_y: 1,
        },
    };

    let super_params = FilterParams::default();
    let analyse_params = FilterParams::default();
    let mask_params = FilterParams::default();

    let script =
        generate_mask_comparison_script(&clip_config, &super_params, &analyse_params, &mask_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask default frame {n}"),
        )?;

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}

#[test]
fn test_mask_kind_values() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let kinds = [0, 1, 2, 3, 4, 5];

    for kind in &kinds {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let analyse_params = FilterParams::default();
        let mask_params = FilterParams {
            kind: Some(*kind),
            ..Default::default()
        };

        let script = generate_mask_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &mask_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with kind={kind}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask kind={kind} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
fn test_mask_ml_values() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let ml_values = [50.0, 100.0, 200.0];

    for ml in &ml_values {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let analyse_params = FilterParams::default();
        let mask_params = FilterParams {
            ml: Some(*ml),
            ..Default::default()
        };

        let script = generate_mask_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &mask_params,
        );

        let env =
            Environment::from_script(&script).with_context(|| format!("Failed with ml={ml}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask ml={ml} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
fn test_mask_gamma_values() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let gamma_values = [0.5, 1.0, 2.0];

    for gamma in &gamma_values {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let analyse_params = FilterParams::default();
        let mask_params = FilterParams {
            gamma: Some(*gamma),
            ..Default::default()
        };

        let script = generate_mask_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &mask_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with gamma={gamma}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask gamma={gamma} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
fn test_mask_time_values() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let time_values = [0.0, 50.0, 100.0];

    for time in &time_values {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let analyse_params = FilterParams::default();
        let mask_params = FilterParams {
            time: Some(*time),
            ..Default::default()
        };

        let script = generate_mask_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &mask_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with time={time}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask time={time} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
fn test_mask_scene_change_thresholds() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let thresholds = [(200, 80), (400, 130)];

    for (thscd1, thscd2) in thresholds {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let analyse_params = FilterParams::default();
        let mask_params = FilterParams {
            thscd1: Some(thscd1),
            thscd2: Some(thscd2),
            ..Default::default()
        };

        let script = generate_mask_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &mask_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with thscd1={thscd1}, thscd2={thscd2}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask thscd1={thscd1},thscd2={thscd2} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
fn test_mask_backward_motion() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";
    let clip_config = TestClipConfig {
        width: 320,
        height: 240,
        format,
        length: 20,
        content_type: ClipContentType::MovingBox {
            speed_x: 3,
            speed_y: 1,
        },
    };

    let super_params = FilterParams::default();
    let analyse_params = FilterParams {
        isb: Some(1),
        ..Default::default()
    };
    let mask_params = FilterParams::default();

    let script =
        generate_mask_comparison_script(&clip_config, &super_params, &analyse_params, &mask_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_mask_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Mask backward frame {n}"),
        )?;

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}
