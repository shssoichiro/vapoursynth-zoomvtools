#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use parameterized::parameterized;
use vapoursynth::{
    frame::FrameRef,
    node::Node,
    prelude::Environment,
    video_info::{Framerate, Property},
};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_block_fps_comparison_script,
    },
};

const PROBE_TEST_NAME: &str = "blockfps_subprocess_probe";

fn assert_block_fps_frame_matches(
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

fn parse_frame_indices() -> Result<Vec<usize>> {
    let raw = std::env::var("BLOCKFPS_PROBE_FRAMES")?;
    raw.split(',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().context("invalid BLOCKFPS_PROBE_FRAMES entry"))
        .collect()
}

fn parse_expected_fps() -> Result<Option<(u64, u64)>> {
    let Some(raw) = std::env::var_os("BLOCKFPS_EXPECTED_FPS") else {
        return Ok(None);
    };
    let raw = raw
        .into_string()
        .map_err(|_| anyhow!("BLOCKFPS_EXPECTED_FPS not utf-8"))?;
    let (num, den) = raw
        .split_once('/')
        .context("BLOCKFPS_EXPECTED_FPS must be NUM/DEN")?;
    Ok(Some((num.parse()?, den.parse()?)))
}

fn parse_expected_num_frames() -> Result<Option<usize>> {
    let Some(raw) = std::env::var_os("BLOCKFPS_EXPECTED_NUM_FRAMES") else {
        return Ok(None);
    };
    Ok(Some(
        raw.into_string()
            .map_err(|_| anyhow!("BLOCKFPS_EXPECTED_NUM_FRAMES not utf-8"))?
            .parse()?,
    ))
}

fn parse_expected_source_frame() -> Result<Option<usize>> {
    let Some(raw) = std::env::var_os("BLOCKFPS_EXPECTED_SOURCE_FRAME") else {
        return Ok(None);
    };
    Ok(Some(
        raw.into_string()
            .map_err(|_| anyhow!("BLOCKFPS_EXPECTED_SOURCE_FRAME not utf-8"))?
            .parse()?,
    ))
}

fn run_probe(
    script: &str,
    format: &str,
    scenario: &str,
    expected_fps: Option<(u64, u64)>,
    expected_frames: Option<usize>,
    frame_indices: &[usize],
    compare_source_frame: Option<usize>,
) -> Result<()> {
    let current_exe = std::env::current_exe()?;
    let mut cmd = Command::new(current_exe);
    cmd.arg("--exact")
        .arg(PROBE_TEST_NAME)
        .arg("--nocapture")
        .env("BLOCKFPS_PROBE_SCRIPT", script)
        .env("BLOCKFPS_PROBE_FORMAT", format)
        .env("BLOCKFPS_PROBE_SCENARIO", scenario)
        .env(
            "BLOCKFPS_PROBE_FRAMES",
            frame_indices
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );

    if let Some((num, den)) = expected_fps {
        cmd.env("BLOCKFPS_EXPECTED_FPS", format!("{num}/{den}"));
    }
    if let Some(expected_frames) = expected_frames {
        cmd.env("BLOCKFPS_EXPECTED_NUM_FRAMES", expected_frames.to_string());
    }
    if let Some(source_frame) = compare_source_frame {
        cmd.env("BLOCKFPS_EXPECTED_SOURCE_FRAME", source_frame.to_string());
    }

    let output = cmd
        .output()
        .context("failed to run BlockFPS probe subprocess")?;
    if output.status.success() {
        return Ok(());
    }

    bail!(
        "BlockFPS probe failed for {scenario}\nstatus={}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

fn assert_block_fps_metadata(
    scenario: &str,
    c_node: &Node<'_>,
    r_node: &Node<'_>,
    expected_fps: Option<(u64, u64)>,
    expected_frames: Option<usize>,
) -> Result<()> {
    let c_info = c_node.info();
    let r_info = r_node.info();

    if c_info.framerate != r_info.framerate {
        bail!(
            "{scenario}: framerate mismatch: C={:?}, Rust={:?}",
            c_info.framerate,
            r_info.framerate,
        );
    }
    if c_info.num_frames != r_info.num_frames {
        bail!(
            "{scenario}: num_frames mismatch: C={}, Rust={}",
            c_info.num_frames,
            r_info.num_frames,
        );
    }

    if let Some((num, den)) = expected_fps {
        let expected = Property::Constant(Framerate {
            numerator: num,
            denominator: den,
        });
        if r_info.framerate != expected {
            bail!(
                "{scenario}: expected Rust fps {:?}, got {:?}",
                expected,
                r_info.framerate,
            );
        }
    }

    if let Some(expected_frames) = expected_frames {
        if r_info.num_frames != expected_frames {
            bail!(
                "{scenario}: expected Rust num_frames {}, got {}",
                expected_frames,
                r_info.num_frames,
            );
        }
    }

    Ok(())
}

#[test]
fn blockfps_subprocess_probe() -> Result<()> {
    let Some(script) = std::env::var_os("BLOCKFPS_PROBE_SCRIPT") else {
        return Ok(());
    };

    let script = script
        .into_string()
        .map_err(|_| anyhow!("BLOCKFPS_PROBE_SCRIPT not utf-8"))?;
    let format = std::env::var("BLOCKFPS_PROBE_FORMAT")?;
    let scenario = std::env::var("BLOCKFPS_PROBE_SCENARIO")?;
    let frame_indices = parse_frame_indices()?;
    let expected_fps = parse_expected_fps()?;
    let expected_frames = parse_expected_num_frames()?;
    let expected_source_frame = parse_expected_source_frame()?;

    let env = Environment::from_script(&script)
        .with_context(|| format!("failed to build VapourSynth environment for {scenario}"))?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;
    let (src_node, _) = env.get_output(2)?;

    assert_block_fps_metadata(&scenario, &c_node, &r_node, expected_fps, expected_frames)?;

    let c_first = c_node.get_frame(0)?;
    let r_first = r_node.get_frame(0)?;
    compare_frame_properties(&c_first, &r_first, &[])?;

    for frame_index in &frame_indices {
        let c_frame = c_node.get_frame(*frame_index)?;
        let r_frame = r_node.get_frame(*frame_index)?;
        assert_block_fps_frame_matches(
            &c_frame,
            &r_frame,
            &format,
            &format!("{scenario} frame {frame_index}"),
        )?;
    }

    if let Some(source_frame) = expected_source_frame {
        let output_frame = *frame_indices
            .first()
            .context("source fallback requested without probe frame index")?;
        let src_frame = src_node.get_frame(source_frame)?;
        let r_frame = r_node.get_frame(output_frame)?;
        assert_block_fps_frame_matches(
            &src_frame,
            &r_frame,
            &format,
            &format!("{scenario} source fallback"),
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_default_params(format: &'static str) -> Result<()> {
    require_mvtools!();

    let clip_config = moving_box_clip(format);
    let script = generate_block_fps_comparison_script(
        &clip_config,
        &FilterParams::default(),
        &FilterParams::default(),
        &FilterParams::default(),
    );

    run_probe(
        &script,
        format,
        "BlockFPS default params",
        Some((25, 1)),
        Some(20),
        &[0, 1, 10, 19],
        None,
    )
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
fn test_block_fps_num_den_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for (num, den, expected_fps, expected_frames) in [
        (48, 1, (48_u64, 1_u64), 39_usize),
        (12, 1, (12_u64, 1_u64), 10_usize),
        (0, 0, (48_u64, 1_u64), 39_usize),
    ] {
        let clip_config = moving_box_clip(format);
        let script = generate_block_fps_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                num: Some(num),
                den: Some(den),
                ..Default::default()
            },
        );

        run_probe(
            &script,
            format,
            &format!("BlockFPS num={num} den={den}"),
            Some(expected_fps),
            Some(expected_frames),
            &[0, 1, expected_frames / 2, expected_frames - 1],
            None,
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_mode_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for mode in 0..=8 {
        let clip_config = moving_box_clip(format);
        let script = generate_block_fps_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                num: Some(48),
                den: Some(1),
                mode: Some(mode),
                ..Default::default()
            },
        );

        run_probe(
            &script,
            format,
            &format!("BlockFPS mode={mode}"),
            Some((48, 1)),
            Some(39),
            &[1, 19, 37],
            None,
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_ml_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for ml in [50.0, 100.0, 200.0] {
        let clip_config = moving_box_clip(format);
        let script = generate_block_fps_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                num: Some(48),
                den: Some(1),
                ml: Some(ml),
                ..Default::default()
            },
        );

        run_probe(
            &script,
            format,
            &format!("BlockFPS ml={ml}"),
            Some((48, 1)),
            Some(39),
            &[1, 19, 37],
            None,
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_blend_values(format: &'static str) -> Result<()> {
    require_mvtools!();

    for blend in [0, 1] {
        let clip_config = moving_box_clip(format);
        let script = generate_block_fps_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                num: Some(48),
                den: Some(1),
                blend: Some(blend),
                ..Default::default()
            },
        );

        run_probe(
            &script,
            format,
            &format!("BlockFPS blend={blend}"),
            Some((48, 1)),
            Some(39),
            &[1, 19, 37],
            None,
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_scene_change_thresholds(format: &'static str) -> Result<()> {
    require_mvtools!();

    for (thscd1, thscd2) in [(200, 80), (800, 200)] {
        let clip_config = moving_box_clip(format);
        let script = generate_block_fps_comparison_script(
            &clip_config,
            &FilterParams::default(),
            &FilterParams::default(),
            &FilterParams {
                num: Some(48),
                den: Some(1),
                thscd1: Some(thscd1),
                thscd2: Some(thscd2),
                ..Default::default()
            },
        );

        run_probe(
            &script,
            format,
            &format!("BlockFPS thscd1={thscd1} thscd2={thscd2}"),
            Some((48, 1)),
            Some(39),
            &[1, 19, 37],
            None,
        )?;
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_block_fps_scene_change_blend_zero_repeats_left_frame(format: &'static str) -> Result<()> {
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
clip = core.std.AssumeFPS(clip, fpsnum=24, fpsden=1)

c_super = core.mv.Super(clip)
c_mvbw = core.mv.Analyse(c_super, isb=True, delta=1)
c_mvfw = core.mv.Analyse(c_super, isb=False, delta=1)
c_block_fps = core.mv.BlockFPS(clip, c_super, c_mvbw, c_mvfw, num=48, den=1, blend=0, thscd1=1, thscd2=1)

r_super = core.zoomv.Super(clip)
r_mvbw = core.zoomv.Analyse(r_super, isb=True, delta=1)
r_mvfw = core.zoomv.Analyse(r_super, isb=False, delta=1)
r_block_fps = core.zoomv.BlockFPS(clip, r_super, r_mvbw, r_mvfw, num=48, den=1, blend=0, thscd1=1, thscd2=1)

c_block_fps.set_output(0)
r_block_fps.set_output(1)
clip.set_output(2)
"#,
    );

    run_probe(
        &script,
        format,
        "BlockFPS scene-change blend=0",
        Some((48, 1)),
        Some(39),
        &[19],
        Some(9),
    )
}
