#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{ClipContentType, FilterParams, TestClipConfig, generate_flow_comparison_script},
};

fn assert_flow_frame_matches(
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

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_default_params(format: &str) -> Result<()> {
    require_mvtools!();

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
    let flow_params = FilterParams::default();

    let script =
        generate_flow_comparison_script(&clip_config, &super_params, &analyse_params, &flow_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_flow_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Flow default frame {n}"),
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
fn test_flow_time_values(format: &str) -> Result<()> {
    require_mvtools!();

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
        let flow_params = FilterParams {
            time: Some(*time),
            ..Default::default()
        };

        let script = generate_flow_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &flow_params,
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

        assert_flow_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Flow time={time} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_mode_values(format: &str) -> Result<()> {
    require_mvtools!();

    let modes = [0, 1];

    for mode in &modes {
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
        let flow_params = FilterParams {
            mode: Some(*mode),
            ..Default::default()
        };

        let script = generate_flow_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &flow_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with mode={mode}"))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        assert_flow_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Flow mode={mode} frame {frame_index}"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_backward_motion(format: &str) -> Result<()> {
    require_mvtools!();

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
    let flow_params = FilterParams::default();

    let script =
        generate_flow_comparison_script(&clip_config, &super_params, &analyse_params, &flow_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_flow_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Flow backward frame {n}"),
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
fn test_flow_scene_change_thresholds(format: &str) -> Result<()> {
    require_mvtools!();

    let thresholds = [(200, 80), (800, 200)];

    for (thscd1, thscd2) in &thresholds {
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
        let flow_params = FilterParams {
            thscd1: Some(*thscd1),
            thscd2: Some(*thscd2),
            ..Default::default()
        };

        let script = generate_flow_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &flow_params,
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

        assert_flow_frame_matches(
            &c_frame,
            &r_frame,
            format,
            &format!("Flow thscd1={thscd1} thscd2={thscd2} frame {frame_index}"),
        )?;
    }

    Ok(())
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
fn test_flow_scene_change_returns_source_frame(format: &str) -> Result<()> {
    require_mvtools!();

    let neutral = neutral_chroma_for_format(format);
    let bright = max_luma_for_format(format);
    let frame_index = 10;

    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip_dark = core.std.BlankClip(width=320, height=240, format={format}, length=10, color=[0, {neutral}, {neutral}])
clip_bright = core.std.BlankClip(width=320, height=240, format={format}, length=10, color=[{bright}, {neutral}, {neutral}])
clip = core.std.Splice([clip_dark, clip_bright], mismatch=False)

c_super = core.mv.Super(clip)
c_vectors = core.mv.Analyse(c_super, delta=1)
c_flow = core.mv.Flow(clip, c_super, c_vectors, thscd1=1, thscd2=1)

r_super = core.zoomv.Super(clip)
r_vectors = core.zoomv.Analyse(r_super, delta=1)
r_flow = core.zoomv.Flow(clip, r_super, r_vectors, thscd1=1, thscd2=1)

c_flow.set_output(0)
r_flow.set_output(1)
clip.set_output(2)
"#
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;
    let (src_node, _) = env.get_output(2)?;

    let c_frame = c_node.get_frame(frame_index)?;
    let r_frame = r_node.get_frame(frame_index)?;
    let src_frame = src_node.get_frame(frame_index)?;

    assert_flow_frame_matches(&c_frame, &r_frame, format, "Flow scene-change C vs Rust")?;
    assert_flow_frame_matches(
        &src_frame,
        &r_frame,
        format,
        "Flow scene-change fallback to source",
    )?;

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_flow_fields_with_tff(format: &str) -> Result<()> {
    require_mvtools!();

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

    let super_params = FilterParams {
        pel: Some(2),
        ..Default::default()
    };
    let analyse_params = FilterParams {
        delta: Some(1),
        ..Default::default()
    };
    let flow_params = FilterParams {
        fields: Some(1),
        tff: Some(1),
        ..Default::default()
    };

    let script =
        generate_flow_comparison_script(&clip_config, &super_params, &analyse_params, &flow_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    let frame_index = clip_config.length / 2;
    let c_frame = c_node.get_frame(frame_index)?;
    let r_frame = r_node.get_frame(frame_index)?;
    assert_flow_frame_matches(&c_frame, &r_frame, format, "Flow fields+tff")?;

    Ok(())
}
