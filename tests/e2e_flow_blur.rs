#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_flow_blur_comparison_script,
    },
};

fn assert_flow_blur_frame_matches(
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

fn neutral_chroma_for_format(format: &str) -> u32 {
    if format.ends_with("P8") {
        128
    } else if format.ends_with("P10") {
        512
    } else {
        32_768
    }
}

fn max_luma_for_format(format: &str) -> u32 {
    if format.ends_with("P8") {
        255
    } else if format.ends_with("P10") {
        1023
    } else {
        65_535
    }
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_flow_blur_comparison_script(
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

        assert_flow_blur_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowBlur default frame {n}"),
        )?;

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_blur_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for blur in [0.0, 50.0, 200.0] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_blur_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                blur: Some(blur),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with blur={blur}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_blur_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowBlur blur={blur} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_prec_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for prec in [1, 2, 4] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_blur_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                prec: Some(prec),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with prec={prec}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_blur_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowBlur prec={prec} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_pel_one(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_flow_blur_comparison_script(
        &clip_config,
        &FilterParams {
            pel: Some(1),
            ..Default::default()
        },
        &FilterParams::default(),
        &FilterParams::default(),
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    let frame_index = clip_config.length / 2;
    let c_frame = c_node.get_frame(frame_index)?;
    let r_frame = r_node.get_frame(frame_index)?;
    assert_flow_blur_frame_matches(&c_frame, &r_frame, format, "FlowBlur pel=1")?;

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_scene_change_thresholds(format: &'static str) -> Result<()> {
    require_mvtools!();

    for (thscd1, thscd2) in [(200, 80), (800, 200)] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_blur_comparison_script(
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

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_blur_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowBlur thscd1={thscd1} thscd2={thscd2} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_blur_scene_change_returns_source_frame(format: &'static str) -> Result<()> {
    require_mvtools!();

    let neutral = neutral_chroma_for_format(format);
    let bright = max_luma_for_format(format);

    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip_dark = core.std.BlankClip(width=320, height=240, format={format}, length=10, color=[0, {neutral}, {neutral}])
clip_bright = core.std.BlankClip(width=320, height=240, format={format}, length=10, color=[{bright}, {neutral}, {neutral}])
clip = core.std.Splice([clip_dark, clip_bright], mismatch=False)

c_super = core.mv.Super(clip)
c_mvbw = core.mv.Analyse(c_super, isb=True, delta=1)
c_mvfw = core.mv.Analyse(c_super, isb=False, delta=1)
c_flow_blur = core.mv.FlowBlur(clip, c_super, c_mvbw, c_mvfw, thscd1=1, thscd2=1)

r_super = core.zoomv.Super(clip)
r_mvbw = core.zoomv.Analyse(r_super, isb=True, delta=1)
r_mvfw = core.zoomv.Analyse(r_super, isb=False, delta=1)
r_flow_blur = core.zoomv.FlowBlur(clip, r_super, r_mvbw, r_mvfw, thscd1=1, thscd2=1)

c_flow_blur.set_output(0)
r_flow_blur.set_output(1)
clip.set_output(2)
"#
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;
    let (src_node, _) = env.get_output(2)?;

    let frame_index = 10;
    let c_frame = c_node.get_frame(frame_index)?;
    let r_frame = r_node.get_frame(frame_index)?;
    let src_frame = src_node.get_frame(frame_index)?;

    assert_flow_blur_frame_matches(
        &c_frame,
        &r_frame,
        format,
        "FlowBlur scene-change C vs Rust",
    )?;
    assert_flow_blur_frame_matches(
        &src_frame,
        &r_frame,
        format,
        "FlowBlur scene-change fallback",
    )?;

    Ok(())
}
