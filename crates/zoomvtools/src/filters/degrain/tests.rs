#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use smallvec::SmallVec;

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    frame::{FramePlanes, FramePlanesMut, FrameView, PlaneRef},
    mv::MotionVector,
    params::{MVPlaneSet, MotionFlags, PlaneSelection, Subpel},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

use super::{Degrain, DegrainOptions, DegrainTuning, MAX_RADIUS};
use crate::filters::analyse::SuperClipInfo;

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

fn super_info(height: usize, hpad: usize, vpad: usize) -> SuperClipInfo {
    SuperClipInfo {
        height: NonZeroUsize::new(height).unwrap(),
        hpad,
        vpad,
        pel: Subpel::Full,
        mode_yuv: MVPlaneSet::YPLANE,
        levels: 1,
    }
}

fn actual_super_width(width: usize, hpad: usize) -> usize {
    width + hpad * 2
}

fn analysis_data(
    width: usize,
    height: usize,
    blk_size_x: usize,
    blk_size_y: usize,
    overlap_x: usize,
    overlap_y: usize,
    blk_x: usize,
    blk_y: usize,
    is_backward: bool,
) -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(blk_size_x).unwrap(),
        blk_size_y: NonZeroUsize::new(blk_size_y).unwrap(),
        pel: Subpel::Full,
        level_count: 1,
        delta_frame: 1,
        is_backward,
        motion_flags: MotionFlags::empty(),
        width: NonZeroUsize::new(width).unwrap(),
        height: NonZeroUsize::new(height).unwrap(),
        overlap_x,
        overlap_y,
        blk_x: NonZeroUsize::new(blk_x).unwrap(),
        blk_y: NonZeroUsize::new(blk_y).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv: NonZeroU8::new(1).unwrap(),
        x_ratio_uv: NonZeroU8::new(1).unwrap(),
        h_padding: 1,
        v_padding: 1,
    }
}

fn degrain_options(limit: u16) -> DegrainOptions {
    DegrainOptions {
        thsad: 400,
        thsad_chroma: 400,
        plane: PlaneSelection::All,
        limit,
        limit_chroma: limit,
        thscd1: 400,
        thscd2: 130,
    }
}

fn frame_view<'a>(plane: &'a [u8], stride: usize) -> FrameView<'a, u8> {
    FrameView::new(
        FramePlanes::new([Some(PlaneRef::new(plane)), None, None]),
        (NonZeroUsize::new(stride).unwrap(), None, None),
    )
}

fn fake_vectors(data: &MVAnalysisData, sad: i64) -> FakeGroupOfPlanes {
    let mut fake_gop = FakeGroupOfPlanes::new(data);
    fake_gop.set_validity(true);
    let plane = fake_gop.plane_mut(0);
    for block in &mut plane.blocks {
        block.vector = MotionVector { x: 0, y: 0, sad };
    }
    fake_gop
}

fn fake_vectors_with_validity(
    data: &MVAnalysisData,
    sad: i64,
    validity: bool,
) -> FakeGroupOfPlanes {
    let mut fake_gop = fake_vectors(data, sad);
    fake_gop.set_validity(validity);
    fake_gop
}

#[test]
fn degrain_render_frame_limits_changes_after_filtering_no_overlap() {
    let backward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, true);
    let forward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, false);
    let degrain = Degrain::<1>::new(
        gray8_info(2, 2),
        actual_super_width(2, 1),
        super_info(2, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        degrain_options(5),
    )
    .unwrap();
    let source = [40u8; 4];
    let backward_super = [100u8; 16];
    let forward_super = [100u8; 16];
    let source_view = frame_view(&source, 2);
    let backward_view = frame_view(&backward_super, 4);
    let forward_view = frame_view(&forward_super, 4);
    let vectors = vec![fake_vectors(&backward, 0), fake_vectors(&forward, 0)];
    let references = [Some(&backward_view), Some(&forward_view)];
    let mut output = [0u8; 4];
    let mut output_planes = FramePlanesMut::new([Some(&mut output), None, None]);

    degrain
        .render_frame(
            &source_view,
            &mut output_planes,
            (NonZeroUsize::new(2).unwrap(), None, None),
            &vectors,
            &references,
        )
        .unwrap();

    assert_eq!(output, [45, 45, 45, 45]);
}

#[test]
fn degrain_render_frame_uses_source_for_unusable_reference_no_overlap() {
    let backward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, true);
    let forward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, false);
    let degrain = Degrain::<1>::new(
        gray8_info(2, 2),
        actual_super_width(2, 1),
        super_info(2, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        degrain_options(255),
    )
    .unwrap();
    let source = [40u8; 4];
    let backward_super = [100u8; 16];
    let source_view = frame_view(&source, 2);
    let backward_view = frame_view(&backward_super, 4);
    let vectors = vec![
        fake_vectors(&backward, 0),
        fake_vectors_with_validity(&forward, 0, false),
    ];
    let references = [Some(&backward_view), None];
    let mut output = [0u8; 4];
    let mut output_planes = FramePlanesMut::new([Some(&mut output), None, None]);

    degrain
        .render_frame(
            &source_view,
            &mut output_planes,
            (NonZeroUsize::new(2).unwrap(), None, None),
            &vectors,
            &references,
        )
        .unwrap();

    assert_eq!(output, [70u8; 4]);
}

#[test]
fn degrain_render_frame_limits_changes_after_filtering_overlap() {
    let backward = analysis_data(8, 8, 4, 4, 2, 2, 3, 3, true);
    let forward = analysis_data(8, 8, 4, 4, 2, 2, 3, 3, false);
    let degrain = Degrain::<1>::new(
        gray8_info(8, 8),
        actual_super_width(8, 1),
        super_info(8, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        degrain_options(5),
    )
    .unwrap();
    let source = [40u8; 64];
    let backward_super = [100u8; 100];
    let forward_super = [100u8; 100];
    let source_view = frame_view(&source, 8);
    let backward_view = frame_view(&backward_super, 10);
    let forward_view = frame_view(&forward_super, 10);
    let vectors = vec![fake_vectors(&backward, 0), fake_vectors(&forward, 0)];
    let references = [Some(&backward_view), Some(&forward_view)];
    let mut output = [0u8; 64];
    let mut output_planes = FramePlanesMut::new([Some(&mut output), None, None]);

    degrain
        .render_frame(
            &source_view,
            &mut output_planes,
            (NonZeroUsize::new(8).unwrap(), None, None),
            &vectors,
            &references,
        )
        .unwrap();

    assert_eq!(output, [45u8; 64]);
}

fn assert_thin_overlap(width: usize, height: usize, expected: [u8; 6]) {
    let backward = analysis_data(
        width,
        height,
        8,
        8,
        4,
        4,
        (width - 4) / 4,
        (height - 4) / 4,
        true,
    );
    let forward = analysis_data(
        width,
        height,
        8,
        8,
        4,
        4,
        (width - 4) / 4,
        (height - 4) / 4,
        false,
    );
    let mut options = degrain_options(255);
    options.thsad = 640;
    let filter = Degrain::<1>::new_with_tuning(
        gray8_info(width, height),
        width + 2,
        super_info(height, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        options,
        DegrainTuning {
            weights: Some(&[1, 2, 1]),
            ..Default::default()
        },
    )
    .unwrap();
    let source = vec![128u8; width * height];
    let reference = vec![128u8; (width + 2) * (height + 2)];
    let source_view = frame_view(&source, width);
    let reference_view = frame_view(&reference, width + 2);
    let vectors = [fake_vectors(&backward, 0), fake_vectors(&forward, 0)];
    let mut output = vec![0u8; width * height];
    filter
        .render_frame(
            &source_view,
            &mut FramePlanesMut::new([Some(&mut output), None, None]),
            (NonZeroUsize::new(width).unwrap(), None, None),
            &vectors,
            &[Some(&reference_view), Some(&reference_view)],
        )
        .unwrap();
    assert_eq!(
        [
            0,
            width - 1,
            (height - 1) * width,
            height * width - 1,
            3 * width + 4,
            4 * width + 3,
        ]
        .map(|index| *output.get(index).unwrap()),
        expected,
        "{width}x{height}"
    );
    if width == 12 && height == 12 {
        assert!(output.iter().all(|&pixel| pixel == 128));
    }
}

#[test]
fn degrain_single_overlap_row_matches_r82() {
    assert_thin_overlap(8, 8, [5, 128, 0, 5, 128, 118]);
    assert_thin_overlap(12, 8, [128, 128, 5, 5, 128, 123]);
}

#[test]
fn degrain_two_overlap_rows_match_r82() {
    assert_thin_overlap(8, 12, [5, 128, 5, 128, 128, 123]);
    assert_thin_overlap(12, 12, [128; 6]);
}

#[test]
fn degrain_new_rejects_wrong_actual_super_width() {
    let backward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, true);
    let forward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, false);

    let Err(err) = Degrain::<1>::new(
        gray8_info(2, 2),
        3,
        super_info(2, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        degrain_options(5),
    ) else {
        panic!("expected malformed super width to be rejected");
    };

    assert_eq!(
        err.to_string(),
        "Degrain: wrong source or super clip frame size"
    );
}

#[test]
fn degrain_new_rejects_radius_above_maximum() {
    let Err(err) = Degrain::<{ MAX_RADIUS + 1 }>::new(
        gray8_info(2, 2),
        actual_super_width(2, 1),
        super_info(2, 1, 1),
        SmallVec::new(),
        degrain_options(5),
    ) else {
        panic!("expected unsupported radius to be rejected");
    };

    assert_eq!(err.to_string(), "Degrain: radius must be between 1 and 6");
}

#[test]
fn tuned_temporal_weights_render_in_temporal_order() {
    for overlap in [0, 2] {
        let (width, blocks) = if overlap == 0 { (12, 3) } else { (8, 3) };
        let mut data = Vec::new();
        for distance in 1..=2 {
            for backward in [true, false] {
                let mut entry = analysis_data(
                    width, width, 4, 4, overlap, overlap, blocks, blocks, backward,
                );
                entry.delta_frame = distance;
                data.push(entry);
            }
        }
        let source = vec![100u8; width * width];
        let refs: Vec<Vec<u8>> = [40, 80, 20, 240]
            .into_iter()
            .map(|v| vec![v; (width + 2) * (width + 2)])
            .collect();
        let source_view = frame_view(&source, width);
        let views: Vec<_> = refs.iter().map(|r| frame_view(r, width + 2)).collect();
        let ref_views: Vec<_> = views.iter().map(Some).collect();
        let vectors: Vec<_> = data.iter().map(|d| fake_vectors(d, 0)).collect();
        for (weights, expected) in [
            (None, 96),
            (Some([1, 1, 1, 1, 1]), 96),
            (Some([1, 4, 6, 4, 1]), 84),
            (Some([1, 0, 1, 0, 0]), 60),
            (Some([0, 0, 0, 0, 0]), 100),
        ] {
            let filter = Degrain::<2>::new_with_tuning(
                gray8_info(width, width),
                width + 2,
                super_info(width, 1, 1),
                SmallVec::from_vec(data.clone()),
                degrain_options(255),
                DegrainTuning {
                    weights: weights.as_ref().map(|w| &w[..]),
                    ..Default::default()
                },
            )
            .unwrap();
            let mut output = vec![0u8; width * width];
            let mut planes = FramePlanesMut::new([Some(&mut output), None, None]);
            filter
                .render_frame(
                    &source_view,
                    &mut planes,
                    (NonZeroUsize::new(width).unwrap(), None, None),
                    &vectors,
                    &ref_views,
                )
                .unwrap();
            assert!(
                output.iter().all(|&pixel| pixel == expected),
                "overlap={overlap} weights={weights:?} output={output:?}"
            );
        }
    }
}

#[test]
fn tuned_weights_reject_bad_length_negative_and_overflow() {
    let backward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, true);
    let forward = analysis_data(2, 2, 2, 2, 0, 0, 1, 1, false);
    for weights in [&[1, 1][..], &[1, -1, 1], &[i64::MAX, 1, 1]] {
        assert!(
            Degrain::<1>::new_with_tuning(
                gray8_info(2, 2),
                4,
                super_info(2, 1, 1),
                SmallVec::from_vec(vec![backward, forward]),
                degrain_options(255),
                DegrainTuning {
                    weights: Some(weights),
                    ..Default::default()
                },
            )
            .is_err()
        );
    }
}

#[test]
fn tuned_sad_endpoints_use_raised_cosine_and_reject_overflow() {
    let mut data = Vec::new();
    for distance in 1..=3 {
        for backward in [true, false] {
            let mut entry = analysis_data(8, 8, 8, 8, 0, 0, 1, 1, backward);
            entry.delta_frame = distance;
            data.push(entry);
        }
    }
    let mut options = degrain_options(255);
    options.thsad = 100;
    options.thsad_chroma = 200;
    options.thscd1 = 0;
    let filter = Degrain::<3>::new_with_tuning(
        gray8_info(8, 8),
        10,
        super_info(8, 1, 1),
        SmallVec::from_vec(data.clone()),
        options,
        DegrainTuning {
            thsad2: Some(500),
            thsadc2: Some(800),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        &filter.thresholds[..],
        &[(100, 200), (300, 500), (500, 800)]
    );
    assert!(
        Degrain::<3>::new_with_tuning(
            gray8_info(8, 8),
            10,
            super_info(8, 1, 1),
            SmallVec::from_vec(data),
            options,
            DegrainTuning {
                thsad2: Some(1_000_000_000_000_000_000),
                ..Default::default()
            },
        )
        .is_err()
    );
}

#[test]
fn tuned_sad_quarter_points_round_half_up_with_fma() {
    let mut data = Vec::new();
    for distance in 1..=4 {
        for backward in [true, false] {
            let mut entry = analysis_data(8, 8, 8, 8, 0, 0, 1, 1, backward);
            entry.delta_frame = distance;
            data.push(entry);
        }
    }
    let mut options = degrain_options(255);
    options.thsad = 14;
    options.thsad_chroma = 28;
    let filter = Degrain::<4>::new_with_tuning(
        gray8_info(8, 8),
        10,
        super_info(8, 1, 1),
        SmallVec::from_vec(data),
        options,
        DegrainTuning {
            thsad2: Some(28),
            thsadc2: Some(14),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        &filter.thresholds[..],
        &[(14, 28), (18, 25), (25, 18), (28, 14)]
    );
}

#[test]
fn weighted_chroma_borders_and_unusable_or_high_sad_references() {
    let backward = analysis_data(10, 10, 4, 4, 0, 0, 2, 2, true);
    let forward = analysis_data(10, 10, 4, 4, 0, 0, 2, 2, false);
    let mut info = gray8_info(10, 10);
    info.format.color_family = ColorFamily::Yuv;
    let mut super_info = super_info(10, 1, 1);
    super_info.mode_yuv = MVPlaneSet::YPLANE | MVPlaneSet::UVPLANES;
    let filter = Degrain::<1>::new_with_tuning(
        info,
        12,
        super_info,
        SmallVec::from_vec(vec![backward, forward]),
        degrain_options(255),
        DegrainTuning {
            weights: Some(&[1, 2, 0]),
            thscd2_percent: Some(100.0),
            ..Default::default()
        },
    )
    .unwrap();
    let source = [40u8; 100];
    let reference = [100u8; 144];
    let source_view = FrameView::new(
        FramePlanes::new([
            Some(PlaneRef::new(&source)),
            Some(PlaneRef::new(&source)),
            Some(PlaneRef::new(&source)),
        ]),
        (
            NonZeroUsize::new(10).unwrap(),
            Some(NonZeroUsize::new(10).unwrap()),
            Some(NonZeroUsize::new(10).unwrap()),
        ),
    );
    let ref_view = FrameView::new(
        FramePlanes::new([
            Some(PlaneRef::new(&reference)),
            Some(PlaneRef::new(&reference)),
            Some(PlaneRef::new(&reference)),
        ]),
        (
            NonZeroUsize::new(12).unwrap(),
            Some(NonZeroUsize::new(12).unwrap()),
            Some(NonZeroUsize::new(12).unwrap()),
        ),
    );
    for (sad, expected) in [(0, 60), (50, 54), (101, 40)] {
        let vectors = [
            fake_vectors(&backward, sad),
            fake_vectors_with_validity(&forward, 0, false),
        ];
        let mut y = [0u8; 100];
        let mut u = [0u8; 100];
        let mut v = [0u8; 100];
        let mut planes = FramePlanesMut::new([Some(&mut y), Some(&mut u), Some(&mut v)]);
        filter
            .render_frame(
                &source_view,
                &mut planes,
                (
                    NonZeroUsize::new(10).unwrap(),
                    Some(NonZeroUsize::new(10).unwrap()),
                    Some(NonZeroUsize::new(10).unwrap()),
                ),
                &vectors,
                &[Some(&ref_view), None],
            )
            .unwrap();
        for plane in [&y, &u, &v] {
            assert_eq!(plane.first(), Some(&expected));
            assert_eq!(plane.last(), Some(&40));
        }
    }
}

#[test]
fn nonuniform_weights_scale_sad_without_rounded_scene_threshold() {
    let backward = analysis_data(4, 4, 4, 4, 0, 0, 1, 1, true);
    let forward = analysis_data(4, 4, 4, 4, 0, 0, 1, 1, false);
    let mut options = degrain_options(255);
    options.thscd1 = 399;
    options.thsad = 100;
    let filter = Degrain::<1>::new_with_tuning(
        gray8_info(4, 4),
        6,
        super_info(4, 1, 1),
        SmallVec::from_vec(vec![backward, forward]),
        options,
        DegrainTuning {
            weights: Some(&[1, 2, 1]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(filter.thresholds.first().unwrap().0, 25);
}
