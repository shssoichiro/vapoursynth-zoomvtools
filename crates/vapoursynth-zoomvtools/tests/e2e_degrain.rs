#![allow(missing_docs)]
#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_degrain_comparison_script,
    },
};

fn clip_config_for_radius(format: &'static str, radius: usize) -> TestClipConfig {
    if radius <= 3 {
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
    } else {
        TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 20,
            content_type: ClipContentType::MovingBox {
                speed_x: 1,
                speed_y: 1,
            },
        }
    }
}

fn assert_degrain_frame_matches(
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

fn compare_degrain_outputs(
    env: &Environment,
    format: &str,
    length: usize,
    radius: usize,
    label: &str,
) -> Result<()> {
    assert!(
        length > radius * 2,
        "clip length must exceed twice the radius"
    );

    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in radius..(length - radius) {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_degrain_frame_matches(&c_frame, &r_frame, format, &format!("{label} frame {n}"))?;

        if n == radius {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}

fn run_degrain_case(
    format: &'static str,
    radius: usize,
    analyse_params: FilterParams,
    degrain_params: FilterParams,
    label: &str,
) -> Result<()> {
    require_mvtools!();

    let clip_config = clip_config_for_radius(format, radius);
    let super_params = FilterParams::default();
    let script = generate_degrain_comparison_script(
        &clip_config,
        &super_params,
        &analyse_params,
        &degrain_params,
        radius,
    );

    let env =
        Environment::from_script(&script).with_context(|| format!("Failed building {label}"))?;
    compare_degrain_outputs(&env, format, clip_config.length, radius, label)
}

fn run_default_degrain_case(format: &'static str, radius: usize) -> Result<()> {
    run_degrain_case(
        format,
        radius,
        FilterParams::default(),
        FilterParams::default(),
        &format!("Degrain{radius} default"),
    )
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain1_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 1)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain2_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 2)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain3_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 3)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain4_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 4)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain5_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 5)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain6_default_params(format: &'static str) -> Result<()> {
    run_default_degrain_case(format, 6)
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain1_threshold_limit_luma(format: &'static str) -> Result<()> {
    run_degrain_case(
        format,
        1,
        FilterParams::default(),
        FilterParams {
            thsad: Some(250),
            plane: Some(0),
            limit: Some(12),
            ..Default::default()
        },
        "Degrain1 threshold_limit_luma",
    )
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain2_overlap_vectors(format: &'static str) -> Result<()> {
    run_degrain_case(
        format,
        2,
        FilterParams {
            blksize: Some(16),
            overlap: Some(4),
            ..Default::default()
        },
        FilterParams::default(),
        "Degrain2 overlap_vectors",
    )
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_degrain3_scene_change_thresholds(format: &'static str) -> Result<()> {
    run_degrain_case(
        format,
        3,
        FilterParams::default(),
        FilterParams {
            thscd1: Some(200),
            thscd2: Some(80),
            ..Default::default()
        },
        "Degrain3 scene_change_thresholds",
    )
}
