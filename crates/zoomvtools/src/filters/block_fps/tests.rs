#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::analyse::SuperClipInfo,
    frame::{FramePlanes, FramePlanesMut, FrameView, PlaneRef},
    mv::MotionVector,
    params::{MVPlaneSet, MotionFlags, Subpel},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

use super::{BlockFPS, BlockFPSOptions};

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

fn super_info(height: usize) -> SuperClipInfo {
    SuperClipInfo {
        height: NonZeroUsize::new(height).unwrap(),
        hpad: 0,
        vpad: 0,
        pel: Subpel::Full,
        mode_yuv: MVPlaneSet::YPLANE,
        levels: 1,
    }
}

fn analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(4).unwrap(),
        blk_size_y: NonZeroUsize::new(4).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward: true,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(8).unwrap(),
        height: NonZeroUsize::new(8).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(2).unwrap(),
        blk_y: NonZeroUsize::new(2).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 0,
        v_padding: 0,
    }
}

fn overlap_analysis_data() -> MVAnalysisData {
    MVAnalysisData {
        overlap_x: 2,
        overlap_y: 2,
        blk_x: NonZeroUsize::new(3).unwrap(),
        blk_y: NonZeroUsize::new(3).unwrap(),
        ..analysis_data()
    }
}

fn gray_view<'a>(plane: &'a [u8]) -> FrameView<'a, u8> {
    FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(plane)), None, None]),
        (NonZeroUsize::new(8).unwrap(), None, None),
    )
}

fn fake_vectors<const N: usize>(
    vectors: [MotionVector; N],
    is_backward: bool,
) -> FakeGroupOfPlanes {
    fake_vectors_with_data(analysis_data(), vectors, is_backward)
}

fn fake_vectors_with_data<const N: usize>(
    mut data: MVAnalysisData,
    vectors: [MotionVector; N],
    is_backward: bool,
) -> FakeGroupOfPlanes {
    data.is_backward = is_backward;
    let mut fake = FakeGroupOfPlanes::new(&data);
    let plane = fake.plane_mut(0);
    for (block, vector) in plane.blocks.iter_mut().zip(vectors) {
        block.vector = vector;
    }
    fake.set_validity(true);
    fake
}

#[test]
fn block_fps_new_rejects_non_positive_ml() {
    for ml in [0.0, -1.0] {
        let mut forward_data = analysis_data();
        forward_data.is_backward = false;

        let Err(err) = BlockFPS::new(
            gray8_info(8, 8),
            Resolution {
                width: 8,
                height: 8,
            },
            super_info(8),
            analysis_data(),
            forward_data,
            BlockFPSOptions { mode: 0, ml },
        ) else {
            panic!("BlockFPS::new should reject non-positive ml");
        };

        assert_eq!(err.to_string(), "BlockFPS: ml must be greater than 0.");
    }
}

#[test]
fn block_fps_render_frame_averages_zero_motion_gray_super_frames() {
    let mut forward_data = analysis_data();
    forward_data.is_backward = false;
    let block_fps = BlockFPS::new(
        gray8_info(8, 8),
        Resolution {
            width: 8,
            height: 8,
        },
        super_info(8),
        analysis_data(),
        forward_data,
        BlockFPSOptions { mode: 0, ml: 100.0 },
    )
    .unwrap();
    let current = gray_view(&[10; 64]);
    let reference = gray_view(&[50; 64]);
    let backward_vectors = fake_vectors(
        [
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ],
        true,
    );
    let forward_vectors = fake_vectors(
        [
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ],
        false,
    );
    let mut output_plane = [0u8; 64];
    let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

    block_fps
        .render_frame(
            &current,
            &reference,
            &mut output,
            (NonZeroUsize::new(8).unwrap(), None, None),
            &backward_vectors,
            &forward_vectors,
            128,
        )
        .unwrap();

    assert_eq!(output_plane, [30; 64]);
}

#[test]
fn block_fps_render_frame_averages_zero_motion_with_overlap() {
    let backward_data = overlap_analysis_data();
    let mut forward_data = backward_data;
    forward_data.is_backward = false;
    let block_fps = BlockFPS::new(
        gray8_info(8, 8),
        Resolution {
            width: 8,
            height: 8,
        },
        super_info(8),
        backward_data,
        forward_data,
        BlockFPSOptions { mode: 0, ml: 100.0 },
    )
    .unwrap();
    let current = gray_view(&[10; 64]);
    let reference = gray_view(&[50; 64]);
    let zero_vectors = [MotionVector { x: 0, y: 0, sad: 0 }; 9];
    let backward_vectors = fake_vectors_with_data(backward_data, zero_vectors, true);
    let forward_vectors = fake_vectors_with_data(forward_data, zero_vectors, false);
    let mut output_plane = [0u8; 64];
    let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

    block_fps
        .render_frame(
            &current,
            &reference,
            &mut output,
            (NonZeroUsize::new(8).unwrap(), None, None),
            &backward_vectors,
            &forward_vectors,
            128,
        )
        .unwrap();

    assert_eq!(output_plane, [30; 64]);
}

#[test]
fn block_fps_render_frame_blends_uncovered_right_edge_in_no_overlap_path() {
    let mut backward_data = analysis_data();
    backward_data.width = NonZeroUsize::new(10).unwrap();
    let mut forward_data = backward_data;
    forward_data.is_backward = false;
    let block_fps = BlockFPS::new(
        gray8_info(10, 8),
        Resolution {
            width: 10,
            height: 8,
        },
        super_info(8),
        backward_data,
        forward_data,
        BlockFPSOptions { mode: 0, ml: 100.0 },
    )
    .unwrap();

    let current_row: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    let reference_row: [u8; 10] = [100, 101, 102, 103, 104, 105, 106, 107, 108, 109];
    let current_plane = current_row.repeat(8);
    let reference_plane = reference_row.repeat(8);
    let current = FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(&current_plane)), None, None]),
        (NonZeroUsize::new(10).unwrap(), None, None),
    );
    let reference = FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(&reference_plane)), None, None]),
        (NonZeroUsize::new(10).unwrap(), None, None),
    );
    let shifted_vectors = fake_vectors(
        [
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
        ],
        true,
    );
    let shifted_forward_vectors = fake_vectors(
        [
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
            MotionVector { x: 4, y: 0, sad: 0 },
        ],
        false,
    );
    let mut output_plane = [0u8; 80];
    let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

    block_fps
        .render_frame(
            &current,
            &reference,
            &mut output,
            (NonZeroUsize::new(10).unwrap(), None, None),
            &shifted_vectors,
            &shifted_forward_vectors,
            128,
        )
        .unwrap();

    let expected_row = [52, 53, 54, 55, 56, 57, 58, 59, 58, 59];
    for row in output_plane.as_chunks::<10>().0 {
        assert_eq!(row, &expected_row);
    }
}

#[test]
fn block_fps_render_frame_blends_uncovered_bottom_edge_in_no_overlap_path() {
    let mut backward_data = analysis_data();
    backward_data.height = NonZeroUsize::new(10).unwrap();
    let mut forward_data = backward_data;
    forward_data.is_backward = false;
    let block_fps = BlockFPS::new(
        gray8_info(8, 10),
        Resolution {
            width: 8,
            height: 10,
        },
        super_info(10),
        backward_data,
        forward_data,
        BlockFPSOptions { mode: 0, ml: 100.0 },
    )
    .unwrap();

    let current_row: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
    let reference_row: [u8; 8] = [100, 101, 102, 103, 104, 105, 106, 107];
    let current_plane = current_row.repeat(10);
    let reference_plane = reference_row.repeat(10);
    let current = FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(&current_plane)), None, None]),
        (NonZeroUsize::new(8).unwrap(), None, None),
    );
    let reference = FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(&reference_plane)), None, None]),
        (NonZeroUsize::new(8).unwrap(), None, None),
    );
    let backward_vectors = fake_vectors(
        [
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ],
        true,
    );
    let forward_vectors = fake_vectors(
        [
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ],
        false,
    );
    let mut output_plane = [0u8; 80];
    let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

    block_fps
        .render_frame(
            &current,
            &reference,
            &mut output,
            (NonZeroUsize::new(8).unwrap(), None, None),
            &backward_vectors,
            &forward_vectors,
            128,
        )
        .unwrap();

    let expected_row = [50, 51, 52, 53, 54, 55, 56, 57];
    for row in output_plane.as_chunks::<8>().0 {
        assert_eq!(row, &expected_row);
    }
}
