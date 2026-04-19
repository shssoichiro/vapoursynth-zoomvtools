#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result, bail};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_depan_estimate_comparison_script,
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
        "vs.YUV420P10", "vs.YUV420P16"
    }
)]
// NOTE: 8-bit path is buggy in C filter
fn test_depan_estimate_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_depan_estimate_comparison_script(&clip_config, &FilterParams::default());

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
            &format!("DepanEstimate default frame {n}"),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!("DepanEstimate default frame {n}"),
        )?;

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}

#[test]
#[ignore = "8-bit path is buggy in C filter"]
fn test_depan_estimate_window_params() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";

    // (winx, winy, wleft, wtop)
    for (winx, winy, wleft, wtop) in [
        (128, 96, 32, 32),
        (160, 120, 80, 60),
        (64, 64, -1, -1), // -1 = centered (C default semantics)
    ] {
        let clip_config = moving_box_clip(format);
        let script = generate_depan_estimate_comparison_script(
            &clip_config,
            &FilterParams {
                winx: Some(winx),
                winy: Some(winy),
                wleft: Some(wleft),
                wtop: Some(wtop),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script).with_context(|| {
            format!("Failed with winx={winx}, winy={winy}, wleft={wleft}, wtop={wtop}")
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
                "DepanEstimate winx={winx},winy={winy},wleft={wleft},wtop={wtop} frame {frame_index}"
            ),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!(
                "DepanEstimate winx={winx},winy={winy},wleft={wleft},wtop={wtop} frame {frame_index}"
            ),
        )?;
    }

    Ok(())
}

#[test]
#[ignore = "8-bit path is buggy in C filter"]
fn test_depan_estimate_motion_tuning_params() -> Result<()> {
    require_mvtools!();

    let format = "vs.YUV420P8";

    // (trust, dxmax, dymax, zoommax, stab, pixaspect)
    for (trust, dxmax, dymax, zoommax, stab, pixaspect) in [
        (4.0, 60, 40, 1.0, 1.0, 1.0),
        (8.0, 30, 20, 1.1, 0.5, 1.094),
        (2.0, 70, 50, 1.05, 2.0, 0.911),
    ] {
        let clip_config = moving_box_clip(format);
        let script = generate_depan_estimate_comparison_script(
            &clip_config,
            &FilterParams {
                trust: Some(trust),
                dxmax: Some(dxmax),
                dymax: Some(dymax),
                zoommax: Some(zoommax),
                stab: Some(stab),
                pixaspect: Some(pixaspect),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script).with_context(|| {
            format!(
                "Failed with trust={trust}, dxmax={dxmax}, dymax={dymax}, zoommax={zoommax}, stab={stab}, pixaspect={pixaspect}"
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
                "DepanEstimate trust={trust},dxmax={dxmax},dymax={dymax},zoommax={zoommax},stab={stab},pixaspect={pixaspect} frame {frame_index}"
            ),
        )?;
        assert_depan_properties_match(
            &c_frame,
            &r_frame,
            &format!(
                "DepanEstimate trust={trust},dxmax={dxmax},dymax={dymax},zoommax={zoommax},stab={stab},pixaspect={pixaspect} frame {frame_index}"
            ),
        )?;
    }

    Ok(())
}
