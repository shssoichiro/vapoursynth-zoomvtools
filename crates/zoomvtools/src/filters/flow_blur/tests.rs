#![allow(clippy::indexing_slicing, reason = "allow in test files")]
#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    frame::{FramePlanes, FramePlanesMut, FrameView, PlaneRef, PlaneSizeTuple},
    mv::MotionVector,
    params::{MotionFlags, Subpel},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

use super::{FlowBlur, FlowBlurOptions};

static Y_REFERENCE: [u8; 4] = [10, 20, 40, 80];
static U_REFERENCE: [u8; 4] = [1, 5, 13, 29];
static V_REFERENCE: [u8; 4] = [4, 8, 20, 32];

fn yuv444_info() -> VideoInfo {
    VideoInfo {
        format: VideoFormat {
            color_family: ColorFamily::Yuv,
            sample_type: SampleType::Integer,
            bits_per_sample: NonZeroU8::new(8).unwrap(),
            bytes_per_sample: NonZeroU8::new(1).unwrap(),
            sub_sampling_w: 0,
            sub_sampling_h: 0,
        },
        resolution: Resolution {
            width: 2,
            height: 1,
        },
        num_frames: 10,
    }
}

fn analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(1).unwrap(),
        blk_size_y: NonZeroUsize::new(1).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(2).unwrap(),
        height: NonZeroUsize::new(1).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(2).unwrap(),
        blk_y: NonZeroUsize::new(1).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 1,
        v_padding: 0,
    }
}

fn resolution_mismatch_info() -> VideoInfo {
    VideoInfo {
        resolution: Resolution {
            width: 3,
            height: 1,
        },
        ..yuv444_info()
    }
}

fn yuv420_info() -> VideoInfo {
    VideoInfo {
        format: VideoFormat {
            color_family: ColorFamily::Yuv,
            sample_type: SampleType::Integer,
            bits_per_sample: NonZeroU8::new(8).unwrap(),
            bytes_per_sample: NonZeroU8::new(1).unwrap(),
            sub_sampling_w: 1,
            sub_sampling_h: 1,
        },
        resolution: Resolution {
            width: 4,
            height: 2,
        },
        num_frames: 10,
    }
}

fn fake_vectors(vector: MotionVector, validity: bool) -> FakeGroupOfPlanes {
    let mut fake_gop = FakeGroupOfPlanes::new(&analysis_data());
    for block in &mut fake_gop.plane_mut(0).blocks {
        block.vector = vector;
    }
    fake_gop.set_validity(validity);
    fake_gop
}

fn subsampling_mismatch_analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        width: NonZeroUsize::new(4).unwrap(),
        height: NonZeroUsize::new(2).unwrap(),
        blk_x: NonZeroUsize::new(4).unwrap(),
        blk_y: NonZeroUsize::new(2).unwrap(),
        ..analysis_data()
    }
}

fn padded_reference_view() -> FrameView<'static, u8> {
    FrameView::new(
        FramePlanes::new([
            Some(PlaneRef::new(&Y_REFERENCE)),
            Some(PlaneRef::new(&U_REFERENCE)),
            Some(PlaneRef::new(&V_REFERENCE)),
        ]),
        plane_sizes(3),
    )
}

fn plane_sizes(stride: usize) -> PlaneSizeTuple {
    let stride = NonZeroUsize::new(stride).unwrap();
    (stride, Some(stride), Some(stride))
}

#[test]
fn flow_blur_render_frame_blurs_active_vectors_on_all_planes() {
    let flow_blur = FlowBlur::new(
        yuv444_info(),
        analysis_data(),
        analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    )
    .unwrap();
    let reference = padded_reference_view();
    let backward = fake_vectors(
        MotionVector {
            x: -1,
            y: 0,
            sad: 0,
        },
        true,
    );
    let forward = fake_vectors(MotionVector { x: 1, y: 0, sad: 0 }, true);
    let mut y = [0u8; 2];
    let mut u = [0u8; 2];
    let mut v = [0u8; 2];
    let mut output = FramePlanesMut::new([Some(&mut y), Some(&mut u), Some(&mut v)]);

    flow_blur
        .render_frame(&reference, &mut output, plane_sizes(2), &backward, &forward)
        .unwrap();

    assert_eq!(y, [30, 30]);
    assert_eq!(u, [9, 9]);
    assert_eq!(v, [14, 14]);
}

#[test]
fn flow_blur_vectors_are_not_usable_when_one_direction_is_invalid() {
    let flow_blur = FlowBlur::new(
        yuv444_info(),
        analysis_data(),
        analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    )
    .unwrap();
    let backward = fake_vectors(
        MotionVector {
            x: -1,
            y: 0,
            sad: 0,
        },
        true,
    );
    let forward = fake_vectors(MotionVector { x: 1, y: 0, sad: 0 }, false);

    assert!(!flow_blur.vectors_are_usable(&backward, &forward, 400, 130));
}

#[test]
fn flow_blur_new_rejects_resolution_mismatch() {
    let Err(err) = FlowBlur::new(
        resolution_mismatch_info(),
        analysis_data(),
        analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    ) else {
        panic!("expected constructor to reject resolution mismatch");
    };

    assert_eq!(
        err.to_string(),
        "FlowBlur: wrong source or super clip frame size."
    );
}

#[test]
fn flow_blur_new_rejects_subsampling_mismatch() {
    let Err(err) = FlowBlur::new(
        yuv420_info(),
        subsampling_mismatch_analysis_data(),
        subsampling_mismatch_analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    ) else {
        panic!("expected constructor to reject subsampling mismatch");
    };

    assert_eq!(
        err.to_string(),
        "FlowBlur: input clip subsampling does not match vector metadata."
    );
}

#[test]
fn flow_blur_plane_reads_valid_negative_vector_from_left_padding_u16() {
    let mut dst = [0u16; 1];
    let reference = [10u16, 20];
    let backward_vx = [0i16];
    let forward_vx = [-1i16];
    let vy = [0i16];

    super::flow_blur_plane(
        &mut dst,
        1,
        &reference,
        2,
        1,
        &backward_vx,
        &forward_vx,
        &vy,
        &vy,
        1,
        1,
        1,
        256,
        1,
        Subpel::Full,
    );

    assert_eq!(dst, [15]);
}
