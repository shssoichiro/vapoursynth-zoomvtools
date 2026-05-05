#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::{Context, Result};
use vapoursynth::{
    api::API,
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::MVAnalysisData,
    mv::MotionVector,
    params::{MotionFlags, Subpel},
    util::get_dbg_mut,
};

use super::FlowInter;

fn blank_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
clip.set_output()
"#,
    );

    Ok(Environment::from_script(&script).context(
        "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
    )?)
}

fn fake_group_of_planes(blk_x: usize, blk_y: usize, vectors: &[(i32, i32)]) -> FakeGroupOfPlanes {
    use std::num::{NonZeroU8, NonZeroUsize};

    assert_eq!(vectors.len(), blk_x * blk_y);

    let analysis_data = MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(blk_x * 8).unwrap(),
        height: NonZeroUsize::new(blk_y * 8).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(blk_x).unwrap(),
        blk_y: NonZeroUsize::new(blk_y).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 0,
        v_padding: 0,
    };

    let mut fake_gop = FakeGroupOfPlanes::new(&analysis_data);
    for (block, (x, y)) in get_dbg_mut(&mut fake_gop.planes, 0)
        .blocks
        .iter_mut()
        .zip(vectors.iter().copied())
    {
        block.vector = MotionVector { x, y, sad: 0 };
    }
    fake_gop.validity = true;
    fake_gop
}

#[test]
fn flow_inter_new_rejects_time_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowInter::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        Some(101.0),
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range time"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "FlowInter: time must be between 0 and 100 % (inclusive)."
    );
}

#[test]
fn flow_inter_new_rejects_non_positive_ml() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowInter::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        Some(0.0),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for non-positive ml"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "FlowInter: ml must be greater than 0.");
}

#[test]
fn flow_inter_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();
    let api = API::get().unwrap();

    let result = FlowInter::new(
        api,
        core,
        node.clone(),
        &node,
        node.clone(),
        node.clone(),
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "FlowInter: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn check_and_pad_mask_small_clones_right_and_bottom_edges() {
    let mut mask = vec![10u8, 20, 77, 0, 0, 0];

    super::check_and_pad_mask_small(&mut mask, 3, 2, 2, 1);

    assert_eq!(mask, vec![10, 20, 20, 10, 20, 20]);
}

#[test]
fn check_and_pad_small_vectors_handles_single_block_grid() {
    let mut vx = vec![3i16, 0, 0, 0, 0, 0];
    let mut vy = vec![5i16, 0, 0, 0, 0, 0];

    super::check_and_pad_small_vectors(&mut vx, &mut vy, 3, 2, 1, 1);

    assert_eq!(vx, vec![3, 0, 0, 3, 0, 0]);
    assert_eq!(vy, vec![5, 5, 5, 0, 0, 0]);
}

#[test]
fn blend_plane_matches_time_weighted_average() {
    let mut dst = vec![0u8; 2];
    let src = vec![10u8, 30];
    let reference = vec![50u8, 70];

    super::blend_plane(&mut dst, &src, &reference, 2, 2, 2, 2, 1, 128);

    assert_eq!(dst, vec![30, 50]);
}

#[test]
fn make_vector_occlusion_mask_time_marks_backward_range() {
    let fake_gop = fake_group_of_planes(2, 1, &[(4, 0), (0, 0)]);

    let mask = super::make_vector_occlusion_mask_time(
        &fake_gop,
        true,
        2,
        1,
        100.0,
        1.0,
        Subpel::Full,
        2,
        1,
        0,
        8,
        8,
    );

    assert_eq!(mask, vec![0, 102]);
}

#[test]
fn make_vector_occlusion_mask_time_marks_forward_range() {
    let fake_gop = fake_group_of_planes(2, 1, &[(4, 0), (0, 0)]);

    let mask = super::make_vector_occlusion_mask_time(
        &fake_gop,
        false,
        2,
        1,
        100.0,
        1.0,
        Subpel::Full,
        2,
        1,
        0,
        8,
        8,
    );

    assert_eq!(mask, vec![102, 102]);
}

#[test]
fn make_vector_occlusion_mask_time_returns_zero_for_single_block() {
    let fake_gop = fake_group_of_planes(1, 1, &[(7, -3)]);

    let mask = super::make_vector_occlusion_mask_time(
        &fake_gop,
        true,
        1,
        1,
        100.0,
        1.0,
        Subpel::Full,
        1,
        1,
        128,
        8,
        8,
    );

    assert_eq!(mask, vec![0]);
}
