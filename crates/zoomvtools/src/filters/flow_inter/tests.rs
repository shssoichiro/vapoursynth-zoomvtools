#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    frame::{FramePlanes, FramePlanesMut, FrameView, PlaneRef, PlaneSizeTuple},
    params::{MotionFlags, Subpel},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

use super::{FlowInter, FlowInterOptions, flow_inter_extra};

fn gray8_info(width: usize, height: usize) -> VideoInfo {
    VideoInfo {
        format: VideoFormat {
            color_family: ColorFamily::Gray,
            sample_type: SampleType::Integer,
            bits_per_sample: NonZeroU8::new(8).unwrap(),
            bytes_per_sample: NonZeroU8::new(1).unwrap(),
            sub_sampling_w: 0,
            sub_sampling_h: 0,
        },
        resolution: Resolution { width, height },
        num_frames: 10,
    }
}

fn analysis_data(width: usize, height: usize) -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(width).unwrap(),
        blk_size_y: NonZeroUsize::new(height).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: true,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(width).unwrap(),
        height: NonZeroUsize::new(height).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(1).unwrap(),
        blk_y: NonZeroUsize::new(1).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 0,
        v_padding: 0,
    }
}

fn gray_view<'a>(plane: &'a [u8], stride: usize) -> FrameView<'a, u8> {
    FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(plane)), None, None]),
        plane_sizes(stride),
    )
}

fn plane_sizes(stride: usize) -> PlaneSizeTuple {
    (NonZeroUsize::new(stride).unwrap(), None, None)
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
fn flow_inter_blend_frame_blends_current_and_future_samples() {
    let mut forward_data = analysis_data(1, 1);
    forward_data.is_backward = false;
    let flow_inter = FlowInter::new(
        gray8_info(1, 1),
        analysis_data(1, 1),
        forward_data,
        FlowInterOptions {
            time: 50.0,
            ml: 100.0,
        },
    )
    .unwrap();
    let current = gray_view(&[20], 1);
    let future = gray_view(&[10], 1);
    let mut output_plane = [0u8; 1];
    let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

    flow_inter
        .blend_frame(&current, &future, &mut output, plane_sizes(1))
        .unwrap();

    assert_eq!(output_plane, [15]);
}

#[test]
fn flow_inter_extra_uses_secondary_vectors_when_masks_keep_them_in_range() {
    let mut dst = vec![99u8; 1];
    let backward = vec![10u8, 4];
    let forward = vec![0u8, 6];
    let zero = vec![0i16];
    let one_pixel_shift = vec![2i16];
    let mask = vec![128u8];

    flow_inter_extra(
        &mut dst,
        1,
        &backward,
        2,
        0,
        &forward,
        2,
        0,
        &zero,
        &zero,
        &zero,
        &zero,
        &mask,
        &mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
        &one_pixel_shift,
        &one_pixel_shift,
        &zero,
        &zero,
    );

    assert_eq!(dst, vec![5]);
}

#[test]
fn flow_inter_simple_reads_valid_negative_vectors_from_left_padding_u16() {
    let mut dst = [0u16; 1];
    let backward = [40u16, 20];
    let forward = [80u16, 100];
    let vx = [-2i16];
    let vy = [0i16];
    let mask = [128u8];

    super::flow_inter_simple(
        &mut dst,
        1,
        &backward,
        2,
        1,
        &forward,
        2,
        1,
        &vx,
        &vx,
        &vy,
        &vy,
        &mask,
        &mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
    );

    assert_eq!(dst, [60]);
}
