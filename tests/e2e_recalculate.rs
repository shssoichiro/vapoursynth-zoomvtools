#![cfg(feature = "e2e")]

#[macro_use]
mod common;

use anyhow::{Context, Result};
use parameterized::parameterized;
use vapoursynth::prelude::Environment;

use crate::common::script_gen::{
    ClipContentType,
    FilterParams,
    TestClipConfig,
    generate_recalculate_comparison_script,
};

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_default_params(format: &str) -> Result<()> {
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
    let recalculate_params = FilterParams::default();

    let script =
        generate_recalculate_comparison_script(&clip_config, &super_params, &recalculate_params);

    let env = Environment::from_script(&script)?;
    let (c_node, _) = env.get_output(0)?;
    let (r_node, _) = env.get_output(1)?;

    for n in 0..clip_config.length {
        let c_frame = c_node.get_frame(n)?;
        let r_frame = r_node.get_frame(n)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();

        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, n);

        let c_analysis = c_props.get_data("MVTools_MVAnalysisData")?;
        let r_analysis = r_props.get_data("MVTools_MVAnalysisData")?;
        compare_analysis_data(c_analysis, r_analysis, n);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_thsad_values(format: &str) -> Result<()> {
    require_mvtools!();

    let thsad_values = [100, 200, 500, 1000];

    for thsad in &thsad_values {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            thsad: Some(*thsad),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with thsad={}", thsad))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *thsad as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_smooth(format: &str) -> Result<()> {
    require_mvtools!();

    let smooth_values = [0, 1];

    for smooth in &smooth_values {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            smooth: Some(*smooth),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with smooth={}", smooth))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *smooth as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_block_sizes(format: &str) -> Result<()> {
    require_mvtools!();

    let block_sizes = [4, 8, 16, 32];

    for blksize in &block_sizes {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 1,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            blksize: Some(*blksize),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with blksize={}", blksize))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *blksize as usize);

        let c_analysis = c_props.get_data("MVTools_MVAnalysisData")?;
        let r_analysis = r_props.get_data("MVTools_MVAnalysisData")?;
        compare_analysis_data(c_analysis, r_analysis, *blksize as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_search_types(format: &str) -> Result<()> {
    require_mvtools!();

    let search_types = [
        (0, "Onetime"),
        (1, "Nstep"),
        (3, "Exhaustive"),
        (4, "Hex2"),
        (5, "UMH"),
        (6, "Horizontal"),
        (7, "Vertical"),
    ];

    for (search, name) in &search_types {
        let clip_config = TestClipConfig {
            width: 128,
            height: 96,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 1,
                speed_y: 0,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            search: Some(*search),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with search type {}", name))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *search as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_truemotion(format: &str) -> Result<()> {
    require_mvtools!();

    let truemotion_values = [0, 1];

    for truemotion in &truemotion_values {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            truemotion: Some(*truemotion),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with truemotion={}", truemotion))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *truemotion as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_overlap(format: &str) -> Result<()> {
    require_mvtools!();

    let overlap_values = [0, 2, 4];

    for overlap in &overlap_values {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            blksize: Some(16), // Use larger block size for overlap testing
            overlap: Some(*overlap),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with overlap={}", overlap))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *overlap as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
#[ignore = "This test may be flaky due to a bug in the C plugin that leaves MVs at the end \
            uninitialized causing them to have random values."]
fn test_recalculate_divide(format: &str) -> Result<()> {
    require_mvtools!();

    let divide_values = [0, 1, 2];

    for divide in &divide_values {
        let clip_config = TestClipConfig {
            width: 320,
            height: 240,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            divide: Some(*divide),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with divide={}", divide))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *divide as usize);

        let c_analysis = c_props.get_data("MVTools_MVAnalysisData")?;
        let r_analysis = r_props.get_data("MVTools_MVAnalysisData")?;
        compare_analysis_data(c_analysis, r_analysis, *divide as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_dct_modes(format: &str) -> Result<()> {
    require_mvtools!();

    let dct_modes = [
        (0, "Spatial"),
        (1, "Dct"),
        (2, "MixedSpatialDct"),
        (3, "AdaptiveSpatialMixed"),
        (4, "AdaptiveSpatialDct"),
        (5, "Satd"),
        (6, "MixedSatdDct"),
        (7, "AdaptiveSatdMixed"),
        (8, "AdaptiveSatdDct"),
        (9, "MixedSadEqSatdDct"),
        (10, "AdaptiveSatdLuma"),
    ];

    for (dct, name) in &dct_modes {
        let clip_config = TestClipConfig {
            width: 128,
            height: 96,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 1,
                speed_y: 0,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            dct: Some(*dct),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with dct mode {}", name))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *dct as usize);
    }

    Ok(())
}

#[parameterized(
    format = {
        "vs.YUV420P8", "vs.YUV420P10", "vs.YUV420P16"
    }
)]
fn test_recalculate_chroma(format: &str) -> Result<()> {
    require_mvtools!();

    let chroma_values = [0, 1];

    for chroma in &chroma_values {
        let clip_config = TestClipConfig {
            width: 256,
            height: 192,
            format,
            length: 10,
            content_type: ClipContentType::MovingBox {
                speed_x: 2,
                speed_y: 1,
            },
        };

        let super_params = FilterParams::default();
        let recalculate_params = FilterParams {
            chroma_analyse: Some(*chroma),
            ..Default::default()
        };

        let script = generate_recalculate_comparison_script(
            &clip_config,
            &super_params,
            &recalculate_params,
        );

        let env = Environment::from_script(&script)
            .with_context(|| format!("Failed with chroma={}", chroma))?;
        let (c_node, _) = env.get_output(0)?;
        let (r_node, _) = env.get_output(1)?;

        let c_frame = c_node.get_frame(5)?;
        let r_frame = r_node.get_frame(5)?;

        let c_props = c_frame.props();
        let r_props = r_frame.props();
        let c_vectors = c_props.get_data("MVTools_vectors")?;
        let r_vectors = r_props.get_data("MVTools_vectors")?;
        compare_vectors_data(c_vectors, r_vectors, *chroma as usize);
    }

    Ok(())
}

fn compare_analysis_data(c_analysis: &[u8], r_analysis: &[u8], test_no: usize) {
    // Expected size difference of 12, to account for removed fields
    assert_eq!(
        c_analysis.len(),
        r_analysis.len() + 12,
        "MVAnalysisData size mismatch, test {test_no}",
    );
    for ((_, c_field), (i, r_field)) in c_analysis
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, _)| {
            // removed fields: magic number (0), version (1), cpu flags (8)
            ![0, 1, 8].contains(i)
        })
        .zip(r_analysis.chunks_exact(4).enumerate())
    {
        let mut c_field = [c_field[0], c_field[1], c_field[2], c_field[3]];
        if i == 6 {
            // ignore cpu flags field on motion flags field
            c_field[0] &= 0b11111110;
        };
        assert_eq!(
            c_field, r_field,
            "MVAnalysisData content mismatch on field {i}, test {test_no}",
        );
    }
}

fn compare_vectors_data(c_vectors: &[u8], r_vectors: &[u8], test_no: usize) {
    assert_eq!(
        c_vectors.len(),
        r_vectors.len(),
        "MVTools_vectors size mismatch, test {test_no}",
    );

    // Compare the size and validity headers
    let (c_header, c_vectors) = c_vectors.split_at(8);
    let (r_header, r_vectors) = r_vectors.split_at(8);
    assert_eq!(
        c_header, r_header,
        "MVTools_vectors headers mismatch, test {test_no}"
    );

    // Parse each motion vector and compare, this makes failures easier to read
    c_vectors
        .chunks_exact(16)
        .zip(r_vectors.chunks_exact(16))
        .enumerate()
        .for_each(|(i, (c_mv, r_mv))| {
            let (c_size, c_mv) = c_mv.split_at(4);
            let (c_x, c_mv) = c_mv.split_at(4);
            let (c_y, c_sad) = c_mv.split_at(4);

            let (r_size, r_mv) = r_mv.split_at(4);
            let (r_x, r_mv) = r_mv.split_at(4);
            let (r_y, r_sad) = r_mv.split_at(4);

            assert_eq!(
                c_size, r_size,
                "Size header mismatch on MV {i}, test {test_no}"
            );
            assert_eq!(c_x, r_x, "X value mismatch on MV {i}, test {test_no}");
            assert_eq!(c_y, r_y, "Y value mismatch on MV {i}, test {test_no}");
            assert_eq!(c_sad, r_sad, "SAD value mismatch on MV {i}, test {test_no}");
        });
}
