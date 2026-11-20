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
        plane_sizes(4),
    )
}

fn plane_sizes(stride: usize) -> PlaneSizeTuple {
    let stride = NonZeroUsize::new(stride).unwrap();
    (stride, Some(stride), Some(stride))
}

#[test]
fn flow_blur_render_frame_blurs_active_vectors_on_all_planes() {
    let flow_blur = FlowBlur::new_with_padded_vectors(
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

    assert_eq!(y, [23, 46]);
    assert_eq!(u, [6, 15]);
    assert_eq!(v, [10, 20]);
}

#[test]
fn flow_blur_vectors_are_not_usable_when_one_direction_is_invalid() {
    let flow_blur = FlowBlur::new_with_padded_vectors(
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

#[test]
fn q14_expansion_matches_horizontal_first_reference_rows() {
    let actual = super::Q14Resize::new(3, 2, 16, 12, 16, 12, 0, 0, 1)
        .unwrap()
        .resize(&[-8, 3, 8, -2, 5, -7]);
    assert_eq!(
        &actual[..16],
        &[-8, -8, -8, -6, -4, -2, 0, 2, 3, 4, 5, 6, 7, 8, 8, 8]
    );
    assert_eq!(
        &actual[80..96],
        &[-5, -5, -5, -4, -2, 0, 1, 3, 3, 3, 2, 2, 2, 2, 2, 2]
    );
    assert_eq!(
        &actual[176..],
        &[-2, -2, -2, -1, 0, 2, 3, 4, 4, 2, -1, -3, -5, -7, -7, -7]
    );
}

#[test]
fn q14_expansion_matches_vertical_first_reference_row() {
    let actual = super::Q14Resize::new(3, 4, 32, 5, 32, 5, 0, 0, 1)
        .unwrap()
        .resize(&[-8, 3, 8, -2, 5, -7, 15, -11, 2, -9, 6, -5]);
    assert_eq!(
        &actual[64..96],
        &[
            7, 7, 7, 7, 7, 7, 6, 5, 4, 3, 2, 1, 0, -1, -2, -3, -3, -3, -3, -3, -3, -2, -2, -2, -2,
            -2, -2, -2, -2, -2, -2, -2
        ]
    );
}

#[test]
fn padded_render_rejects_invalid_reference_and_destination_spans() {
    let filter = FlowBlur::new_with_padded_vectors(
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
    let forward = fake_vectors(MotionVector { x: 1, y: 0, sad: 0 }, true);
    for (ref_len, ref_stride, dst_len, dst_stride) in
        [(4, 3, 2, 2), (3, 4, 2, 2), (4, 4, 1, 2), (4, 4, 2, 1)]
    {
        let reference = FrameView::new(
            FramePlanes::new([
                Some(PlaneRef::new(&Y_REFERENCE[..ref_len])),
                Some(PlaneRef::new(&U_REFERENCE)),
                Some(PlaneRef::new(&V_REFERENCE)),
            ]),
            plane_sizes(ref_stride),
        );
        let mut y = [0u8; 2];
        let mut u = [0u8; 2];
        let mut v = [0u8; 2];
        let mut output = FramePlanesMut::new([Some(&mut y[..dst_len]), Some(&mut u), Some(&mut v)]);
        assert!(
            filter
                .render_frame(
                    &reference,
                    &mut output,
                    plane_sizes(dst_stride),
                    &backward,
                    &forward
                )
                .is_err()
        );
    }
}

#[test]
fn legacy_constructor_rejects_singleton_grid() {
    assert!(
        FlowBlur::new(
            yuv444_info(),
            analysis_data(),
            analysis_data(),
            FlowBlurOptions {
                blur: 100.0,
                prec: 1
            }
        )
        .is_err()
    );
}

#[test]
fn padded_render_rejects_truncated_last_rows() {
    let data = MVAnalysisData {
        height: NonZeroUsize::new(2).unwrap(),
        blk_y: NonZeroUsize::new(2).unwrap(),
        v_padding: 1,
        ..analysis_data()
    };
    let info = VideoInfo {
        format: VideoFormat {
            color_family: ColorFamily::Gray,
            ..yuv444_info().format
        },
        resolution: Resolution {
            width: 2,
            height: 2,
        },
        ..yuv444_info()
    };
    let filter = FlowBlur::new_with_padded_vectors(
        info,
        data,
        data,
        FlowBlurOptions {
            blur: 100.0,
            prec: 1,
        },
    )
    .unwrap();
    let vectors = FakeGroupOfPlanes::new(&data);
    let reference_samples = [50u8; 16];
    for (ref_len, dst_len) in [(15, 4), (16, 3)] {
        let reference = FrameView::new(
            FramePlanes::new([
                Some(PlaneRef::new(&reference_samples[..ref_len])),
                None,
                None,
            ]),
            (NonZeroUsize::new(4).unwrap(), None, None),
        );
        let mut pixels = [0; 4];
        let mut output = FramePlanesMut::new([Some(&mut pixels[..dst_len]), None, None]);
        assert!(
            filter
                .render_frame(
                    &reference,
                    &mut output,
                    (NonZeroUsize::new(2).unwrap(), None, None),
                    &vectors,
                    &vectors,
                )
                .is_err()
        );
    }
}

#[test]
fn padded_render_saturates_and_clamps_large_signed_vectors() {
    let filter = FlowBlur::new_with_padded_vectors(
        yuv444_info(),
        analysis_data(),
        analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    )
    .unwrap();
    let backward = fake_vectors(MotionVector { x: 0, y: 0, sad: 0 }, true);
    // -31072 is the result of wrapping 100000 to i16 rather than saturating.
    for (x, expected_y, expected_u, expected_v) in [
        (100_000, [46, 60], [15, 21], [20, 26]),
        (-31_072, [15, 23], [3, 6], [6, 10]),
    ] {
        let forward = fake_vectors(MotionVector { x, y: 0, sad: 0 }, true);
        let mut y = [0u8; 2];
        let mut u = [0u8; 2];
        let mut v = [0u8; 2];
        let mut out = FramePlanesMut::new([Some(&mut y), Some(&mut u), Some(&mut v)]);
        filter
            .render_frame(
                &padded_reference_view(),
                &mut out,
                plane_sizes(2),
                &backward,
                &forward,
            )
            .unwrap();
        assert_eq!(y, expected_y);
        assert_eq!(u, expected_u);
        assert_eq!(v, expected_v);
    }
}

#[test]
fn padded_render_rejects_a_different_vector_grid() {
    let filter = FlowBlur::new_with_padded_vectors(
        yuv444_info(),
        analysis_data(),
        analysis_data(),
        FlowBlurOptions {
            blur: 200.0,
            prec: 1,
        },
    )
    .unwrap();
    let vectors = fake_vectors(MotionVector { x: 0, y: 0, sad: 0 }, true);
    let other = FakeGroupOfPlanes::new(&MVAnalysisData {
        blk_x: NonZeroUsize::new(1).unwrap(),
        ..analysis_data()
    });
    let mut y = [0u8; 2];
    let mut u = [0u8; 2];
    let mut v = [0u8; 2];
    let mut out = FramePlanesMut::new([Some(&mut y), Some(&mut u), Some(&mut v)]);
    assert!(
        filter
            .render_frame(
                &padded_reference_view(),
                &mut out,
                plane_sizes(2),
                &vectors,
                &other
            )
            .is_err()
    );
}

#[test]
fn padded_chroma_shifts_before_vertical_first_expansion() {
    let data = MVAnalysisData {
        width: NonZeroUsize::new(64).unwrap(),
        height: NonZeroUsize::new(10).unwrap(),
        blk_x: NonZeroUsize::new(3).unwrap(),
        blk_y: NonZeroUsize::new(4).unwrap(),
        blk_size_x: NonZeroUsize::new(24).unwrap(),
        blk_size_y: NonZeroUsize::new(4).unwrap(),
        overlap_x: 4,
        overlap_y: 2,
        x_ratio_uv: NonZeroU8::new(2).unwrap(),
        y_ratio_uv: NonZeroU8::new(2).unwrap(),
        h_padding: 4,
        v_padding: 2,
        ..analysis_data()
    };
    let info = VideoInfo {
        resolution: Resolution {
            width: 64,
            height: 10,
        },
        ..yuv420_info()
    };
    let filter = FlowBlur::new_with_padded_vectors(
        info,
        data,
        data,
        FlowBlurOptions {
            blur: 100.0,
            prec: 1,
        },
    )
    .unwrap();
    let input = [-15, 7, 17, -3, 11, -13, 31, -21, 5, -17, 13, -9];
    let chroma = super::vector_small_mask_y_to_uv(&input, 2);
    let zero = [0; 12];
    let pair = super::resize_vector_pair(
        filter.upsizer_uv.as_ref().unwrap(),
        data.blk_x,
        NonZeroUsize::new(32).unwrap(),
        &chroma,
        &zero,
    );
    assert_eq!(
        &pair.vx_full[64..96],
        &[
            7, 7, 7, 7, 7, 7, 6, 5, 4, 3, 2, 1, 0, -1, -2, -3, -3, -3, -3, -3, -3, -2, -2, -2, -2,
            -2, -2, -2, -2, -2, -2, -2,
        ]
    );
}
