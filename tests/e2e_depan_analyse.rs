#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result, bail};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_depan_analyse_comparison_script,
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

fn assert_depan_frame_matches(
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

fn assert_depan_properties_match(
    c_frame: &FrameRef,
    r_frame: &FrameRef,
    context: &str,
) -> Result<()> {
    let c_props = c_frame.props();
    let r_props = r_frame.props();

    for key in ["Depan_dx", "Depan_dy", "Depan_zoom", "Depan_rot"] {
        let c_val = c_props
            .get_float(key)
            .with_context(|| format!("{context}: missing C property {key}"))?;
        let r_val = r_props
            .get_float(key)
            .with_context(|| format!("{context}: missing Rust property {key}"))?;

        let diff = (c_val - r_val).abs();
        if diff > 0.01 {
            bail!("{context}: {key} mismatch: C={c_val}, Rust={r_val}, diff={diff}");
        }
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
#[ignore = "C filter always segfaults"]
fn test_depan_analyse_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_depan_analyse_comparison_script(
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

        assert_depan_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("DepanAnalyse default frame {n}"),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!("DepanAnalyse default frame {n}"),
        )?;

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}

#[test]
#[ignore = "C filter always segfaults"]
fn test_depan_analyse_zoom_rot_flags() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";

    for (zoom, rot) in [(0, 0), (1, 0), (0, 1)] {
        let clip_config = moving_box_clip(format);
        let script = generate_depan_analyse_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                zoom: Some(zoom),
                rot: Some(rot),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with zoom={zoom}, rot={rot}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_depan_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("DepanAnalyse zoom={zoom},rot={rot} frame {frame_index}"),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!("DepanAnalyse zoom={zoom},rot={rot} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[test]
#[ignore = "C filter always segfaults"]
fn test_depan_analyse_motion_tuning_params() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";

    for (pixaspect, error, wrong, zerow) in [
        (1.0, 15.0, 10.0, 0.05),
        (1.094, 5.0, 5.0, 0.0),
        (0.911, 30.0, 20.0, 0.1),
    ] {
        let clip_config = moving_box_clip(format);
        let script = generate_depan_analyse_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                pixaspect: Some(pixaspect),
                error: Some(error),
                wrong: Some(wrong),
                zerow: Some(zerow),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script).with_context(|| {
            format!(
                "Failed with pixaspect={pixaspect}, error={error}, wrong={wrong}, zerow={zerow}"
            )
        })?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_depan_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!(
                "DepanAnalyse pixaspect={pixaspect},error={error},wrong={wrong},zerow={zerow} frame {frame_index}"
            ),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!(
                "DepanAnalyse pixaspect={pixaspect},error={error},wrong={wrong},zerow={zerow} frame {frame_index}"
            ),
        )?;
    }

    Ok(())
}
