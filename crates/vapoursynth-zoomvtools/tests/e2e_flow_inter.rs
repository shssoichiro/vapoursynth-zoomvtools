#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_flow_inter_comparison_script,
    },
};

fn assert_flow_inter_frame_matches(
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
fn test_flow_inter_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_flow_inter_comparison_script(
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

        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter default frame {n}"),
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
fn test_flow_inter_overlap(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_flow_inter_comparison_script(
        &clip_config,
        &FilterParams::default(),
        &FilterParams {
            blksize: Some(16),
            overlap: Some(4),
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

        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter overlap frame {n}"),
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
fn test_flow_inter_time_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for time in [0.0, 50.0, 100.0] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_inter_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                time: Some(time),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with time={time}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter time={time} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_inter_ml_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for ml in [50.0, 100.0, 200.0] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_inter_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                ml: Some(ml),
                ..Default::default()
            },
        );

        let env =
            Environment::from_script(&script).with_context(|| format!("Failed with ml={ml}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter ml={ml} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_inter_blend_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for blend in [0, 1] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_inter_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                blend: Some(blend),
                ..Default::default()
            },
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with blend={blend}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;
        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter blend={blend} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_inter_scene_change_thresholds(format: &'static str) -> Result<()> {
    require_mvtools!();

    for (thscd1, thscd2) in [(200, 80), (800, 200)] {
        let clip_config = moving_box_clip(format);
        let script = generate_flow_inter_comparison_script(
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
        assert_flow_inter_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("FlowInter thscd1={thscd1} thscd2={thscd2} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_inter_scene_change_repeat_on_blend_disabled(format: &'static str) -> Result<()> {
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
c_flow_inter = core.mv.FlowInter(clip, c_super, c_mvbw, c_mvfw, blend=0, thscd1=1, thscd2=1)

r_super = core.zoomv.Super(clip)
r_mvbw = core.zoomv.Analyse(r_super, isb=True, delta=1)
r_mvfw = core.zoomv.Analyse(r_super, isb=False, delta=1)
r_flow_inter = core.zoomv.FlowInter(clip, r_super, r_mvbw, r_mvfw, blend=0, thscd1=1, thscd2=1)

c_flow_inter.set_output(0)
r_flow_inter.set_output(1)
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

    assert_flow_inter_frame_matches(
        &c_frame,
        &r_frame,
        format,
        "FlowInter scene-change C vs Rust",
    )?;

    if format.ends_with("P8") {
        // COMPAT: This synthetic threshold setup reliably forces C fallback only for 8-bit.
        // For >8-bit, C output can differ from source while still matching Rust parity.
        assert_flow_inter_frame_matches(
            &src_frame,
            &r_frame,
            format,
            "FlowInter scene-change blend=0 fallback",
        )?;
    }

    Ok(())
}
