#![allow(missing_docs)]
#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::prelude::Environment;

use crate::common::{
    comparison::{ComparisonConfig, assert_frames_match, compare_frame_properties},
    script_gen::{
        ClipContentType, FilterParams, TestClipConfig, generate_compensate_comparison_script,
    },
};

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_compensate_default_params(format: &str) -> Result<()> {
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
    let compensate_params = FilterParams::default();

    let script = generate_compensate_comparison_script(
        &clip_config,
        &super_params,
        &analyse_params,
        &compensate_params,
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    let config = ComparisonConfig::default();
    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        if format.ends_with("P8") {
            assert_frames_match::<u8>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate default frame {}", n),
            )?;
        } else {
            assert_frames_match::<u16>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate default frame {}", n),
            )?;
        }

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
fn test_compensate_time_values(format: &str) -> Result<()> {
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
        let compensate_params = FilterParams {
            time: Some(*time),
            ..Default::default()
        };

        let script = generate_compensate_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &compensate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with time={}", time))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        let config = ComparisonConfig::default();
        if format.ends_with("P8") {
            assert_frames_match::<u8>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate time={} frame {}", time, frame_index),
            )?;
        } else {
            assert_frames_match::<u16>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate time={} frame {}", time, frame_index),
            )?;
        }
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_compensate_thsad_values(format: &str) -> Result<()> {
    require_mvtools!();

    let thsad_values = [100, 2000];

    for thsad in &thsad_values {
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
        let compensate_params = FilterParams {
            thsad: Some(*thsad),
            ..Default::default()
        };

        let script = generate_compensate_comparison_script(
            &clip_config,
            &super_params,
            &analyse_params,
            &compensate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with thsad={}", thsad))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_first = c_node.get_frame(0)?;
        let r_first = r_node.get_frame(0)?;
        compare_frame_properties(&c_first, &r_first, &[])?;

        let frame_index = clip_config.length / 2;
        let c_frame = c_node.get_frame(frame_index)?;
        let r_frame = r_node.get_frame(frame_index)?;

        let config = ComparisonConfig::default();
        if format.ends_with("P8") {
            assert_frames_match::<u8>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate thsad={} frame {}", thsad, frame_index),
            )?;
        } else {
            assert_frames_match::<u16>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate thsad={} frame {}", thsad, frame_index),
            )?;
        }
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_compensate_backward_motion(format: &str) -> Result<()> {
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
    let compensate_params = FilterParams::default();

    let script = generate_compensate_comparison_script(
        &clip_config,
        &super_params,
        &analyse_params,
        &compensate_params,
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    let config = ComparisonConfig::default();
    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        if format.ends_with("P8") {
            assert_frames_match::<u8>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate backward frame {}", n),
            )?;
        } else {
            assert_frames_match::<u16>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate backward frame {}", n),
            )?;
        }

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
fn test_compensate_overlap(format: &str) -> Result<()> {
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
    let analyse_params = FilterParams {
        blksize: Some(16),
        overlap: Some(4),
        ..Default::default()
    };
    let compensate_params = FilterParams::default();

    let script = generate_compensate_comparison_script(
        &clip_config,
        &super_params,
        &analyse_params,
        &compensate_params,
    );

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    let config = ComparisonConfig::default();
    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        if format.ends_with("P8") {
            assert_frames_match::<u8>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate overlap frame {}", n),
            )?;
        } else {
            assert_frames_match::<u16>(
                &c_frame,
                &r_frame,
                &config,
                &format!("Compensate overlap frame {}", n),
            )?;
        }

        if n == 0 {
            compare_frame_properties(&c_frame, &r_frame, &[])?;
        }
    }

    Ok(())
}
