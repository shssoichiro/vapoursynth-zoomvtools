#![allow(missing_docs)]
#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::{frame::FrameRef, prelude::Environment};

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{ClipContentType, FilterParams, TestClipConfig},
};

fn finest_content_script(content_type: &ClipContentType) -> String {
    match content_type {
        ClipContentType::MovingBox { speed_x, speed_y } => format!(
            r#"
# Create a base clip with a simple pattern (white center on black background)
box_size = min(clip.width, clip.height) // 4
border_h = (clip.width - box_size) // 2
border_v = (clip.height - box_size) // 2

# Create white box in center
base = core.std.BlankClip(clip, color=[0, 128, 128])
box = core.std.BlankClip(clip, width=box_size, height=box_size, color=[255, 128, 128])
box_bordered = core.std.AddBorders(box, left=border_h, right=border_h, top=border_v, bottom=border_v, color=[0, 128, 128])

# Shift the pattern per frame to create motion
def shift_clip(n):
    # Ensure shifts are mod 2 for YUV420 chroma alignment.
    shift_x = ((n * {speed_x}) % (clip.width - box_size)) & ~1
    shift_y = ((n * {speed_y}) % (clip.height - box_size)) & ~1
    if shift_x == 0 and shift_y == 0:
        return box_bordered
    cropped = core.std.Crop(box_bordered, left=shift_x, top=shift_y, right=0, bottom=0)
    shifted = core.std.AddBorders(cropped, left=0, top=0, right=shift_x, bottom=shift_y, color=[0, 128, 128])
    return shifted

clip = core.std.FrameEval(clip, shift_clip)
"#,
        ),
        _ => String::new(),
    }
}

fn assert_finest_frame_matches(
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

fn run_finest_case(format: &'static str, super_params: FilterParams, label: &str) -> Result<()> {
    require_mvtools!();

    let clip_config = TestClipConfig {
        width: 160,
        height: 128,
        format,
        length: 8,
        content_type: ClipContentType::MovingBox {
            speed_x: 2,
            speed_y: 2,
        },
    };

    let super_kwargs_string = super_params.to_kwargs();
    let super_kwargs = if super_kwargs_string.is_empty() {
        String::new()
    } else {
        format!(", {super_kwargs_string}")
    };

    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Finest
c_super = core.mv.Super(clip{super_kwargs})
c_finest = core.mv.Finest(c_super)

# Apply Rust ZoomVTools: Super -> Finest
r_super = core.zoomv.Super(clip{super_kwargs})
r_finest = core.zoomv.Finest(r_super)

c_finest.set_output(0)
r_finest.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = finest_content_script(&clip_config.content_type),
        super_kwargs = super_kwargs,
    );
    let env =
        Environment::from_script(&script).with_context(|| format!("Failed building {label}"))?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        assert_finest_frame_matches(&c_frame, &r_frame, format, &format!("{label} frame {n}"))?;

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
#[ignore = "C version segfaults with pel=1"]
fn test_finest_pel_one(format: &'static str) -> Result<()> {
    run_finest_case(
        format,
        FilterParams {
            pel: Some(1),
            ..Default::default()
        },
        "Finest pel=1",
    )
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_finest_pel_two(format: &'static str) -> Result<()> {
    run_finest_case(
        format,
        FilterParams {
            pel: Some(2),
            ..Default::default()
        },
        "Finest pel=2",
    )
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
#[ignore = "C version has uninitialized pixels on right border which lead to mismatch, not our bug"]
fn test_finest_pel_four(format: &'static str) -> Result<()> {
    run_finest_case(
        format,
        FilterParams {
            pel: Some(4),
            ..Default::default()
        },
        "Finest pel=4",
    )
}
