#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::analyse::{Analyse, AnalyseOptions, SuperClipInfo},
    frame::{Frame, FramePlane},
    mv::MotionVector,
    params::{DctMode, DivideMode, MVPlaneSet, MotionFlags, PenaltyScaling, SearchType, Subpel},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

fn yuv420p8_super_info() -> (VideoInfo, SuperClipInfo) {
    let format = VideoFormat {
        color_family: ColorFamily::Yuv,
        sample_type: SampleType::Integer,
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        bytes_per_sample: NonZeroU8::new(1).unwrap(),
        sub_sampling_w: 1,
        sub_sampling_h: 1,
    };
    let info = VideoInfo {
        format,
        resolution: Resolution {
            width: 672,
            height: 2750,
        },
        num_frames: 10,
    };
    let super_info = SuperClipInfo {
        height: NonZeroUsize::new(480).unwrap(),
        hpad: 16,
        vpad: 16,
        pel: Subpel::Half,
        mode_yuv: MVPlaneSet::YUVPLANES,
        levels: 8,
    };
    (info, super_info)
}

#[test]
fn analyse_new_defaults_match_vapoursynth_filter_defaults() {
    let (info, super_info) = yuv420p8_super_info();

    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();

    assert_eq!(analyse.search_type(), SearchType::Hex2);
    assert_eq!(analyse.search_type_coarse(), SearchType::Exhaustive);
    assert_eq!(analyse.search_param(), 2);
    assert_eq!(analyse.pel_search(), 2);
    assert_eq!(analyse.penalty_level(), PenaltyScaling::Linear);
    assert!(analyse.global());
    assert_eq!(analyse.penalty_new(), 50);
    assert_eq!(analyse.penalty_zero(), 50);
    assert_eq!(analyse.penalty_global(), 0);
    assert_eq!(analyse.dct_mode(), DctMode::Spatial);
    assert_eq!(analyse.divide_extra(), DivideMode::None);
    assert_eq!(analyse.bad_range(), 24);
    assert!(analyse.meander());
    assert!(!analyse.try_many());
    assert!(!analyse.fields());
    assert_eq!(analyse.tff(), None);
    assert_eq!(analyse.lambda(), 1000);
    assert_eq!(analyse.lambda_sad(), 1200);
    assert_eq!(analyse.bad_sad(), 10_000);

    let data = analyse.analysis_data();
    assert_eq!(data.blk_size_x.get(), 8);
    assert_eq!(data.blk_size_y.get(), 8);
    assert_eq!(data.pel, Subpel::Half);
    assert_eq!(data.delta_frame, 1);
    assert!(!data.is_backward);
    assert_eq!(data.motion_flags, MotionFlags::USE_CHROMA_MOTION);
    assert_eq!(data.width.get(), 640);
    assert_eq!(data.height.get(), 480);
    assert_eq!(data.h_padding, 16);
    assert_eq!(data.v_padding, 16);
    assert!(analyse.analysis_data_divided().is_none());
}

#[test]
fn analyse_new_rejects_invalid_block_size() {
    let (info, super_info) = yuv420p8_super_info();
    let options = AnalyseOptions {
        blk_size_x: Some(3),
        blk_size_y: Some(3),
        ..AnalyseOptions::default()
    };

    let err = Analyse::new(info, super_info, options).unwrap_err();

    assert!(err.to_string().contains("block size must be"));
}

#[test]
fn analyse_new_divide_builds_divided_analysis_data() {
    let (info, super_info) = yuv420p8_super_info();
    let options = AnalyseOptions {
        divide_extra: Some(DivideMode::Original),
        ..AnalyseOptions::default()
    };

    let analyse = Analyse::new(info, super_info, options).unwrap();
    let divided = analyse.analysis_data_divided().unwrap();

    assert_eq!(divided.blk_size_x.get(), 4);
    assert_eq!(divided.blk_size_y.get(), 4);
    assert_eq!(divided.blk_x.get(), analyse.analysis_data().blk_x.get() * 2);
    assert_eq!(divided.blk_y.get(), analyse.analysis_data().blk_y.get() * 2);
    assert_eq!(divided.level_count, analyse.analysis_data().level_count + 1);
}

fn tiny_super_frame() -> Frame<u8> {
    let y = FramePlane::new(
        vec![0u8; 672 * 2750].into_boxed_slice(),
        NonZeroUsize::new(672).unwrap(),
        NonZeroUsize::new(2750).unwrap(),
        NonZeroUsize::new(672).unwrap(),
    )
    .unwrap();
    let u = FramePlane::new(
        vec![0u8; 336 * 1375].into_boxed_slice(),
        NonZeroUsize::new(336).unwrap(),
        NonZeroUsize::new(1375).unwrap(),
        NonZeroUsize::new(336).unwrap(),
    )
    .unwrap();
    let v = FramePlane::new(
        vec![0u8; 336 * 1375].into_boxed_slice(),
        NonZeroUsize::new(336).unwrap(),
        NonZeroUsize::new(1375).unwrap(),
        NonZeroUsize::new(336).unwrap(),
    )
    .unwrap();
    Frame::new([Some(y), Some(u), Some(v)])
}

#[test]
fn analyse_divides_single_block_row() {
    let (mut info, mut super_info) = yuv420p8_super_info();
    info.format.color_family = ColorFamily::Gray;
    info.format.sub_sampling_w = 0;
    info.format.sub_sampling_h = 0;
    info.resolution = Resolution {
        width: 64,
        height: 40,
    };
    super_info.height = NonZeroUsize::new(8).unwrap();
    super_info.pel = Subpel::Full;
    super_info.mode_yuv = MVPlaneSet::YPLANE;
    super_info.levels = 1;
    let frame = |value: u8| {
        let plane = FramePlane::new(
            vec![value; 64 * 40].into_boxed_slice(),
            NonZeroUsize::new(64).unwrap(),
            NonZeroUsize::new(40).unwrap(),
            NonZeroUsize::new(64).unwrap(),
        )
        .unwrap();
        Frame::new([Some(plane), None, None])
    };
    let src = frame(100);
    let reference = frame(90);
    for divide in [DivideMode::Original, DivideMode::Median] {
        let analyse = Analyse::new(
            info,
            super_info,
            AnalyseOptions {
                levels: Some(1),
                divide_extra: Some(divide),
                ..AnalyseOptions::default()
            },
        )
        .unwrap();
        let output = analyse
            .analyse_frame(
                1,
                &src.as_view().unwrap(),
                Some(&reference.as_view().unwrap()),
                None,
                None,
            )
            .unwrap();
        assert_eq!(
            (
                output.analysis_data.blk_x.get(),
                output.analysis_data.blk_y.get()
            ),
            (8, 2)
        );
        let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
        decoded.update(&output.vectors.block_data).unwrap();
        assert!(decoded.is_valid());
        for i in 0..16 {
            let vector = decoded.get_block(0, i).vector;
            assert_eq!((vector.x, vector.y, vector.sad), (0, 0, 160));
        }
    }
}

#[test]
fn single_level_analysis_renders_and_decodes_with_large_padding() {
    let (mut info, mut super_info) = yuv420p8_super_info();
    info.format.color_family = ColorFamily::Gray;
    info.format.sub_sampling_w = 0;
    info.format.sub_sampling_h = 0;
    info.resolution = Resolution {
        width: 48,
        height: 48,
    };
    super_info.height = NonZeroUsize::new(16).unwrap();
    super_info.pel = Subpel::Full;
    super_info.mode_yuv = MVPlaneSet::YPLANE;
    super_info.levels = 1;
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            blk_size_x: Some(16),
            levels: Some(1),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let plane = FramePlane::new(
        (0..48 * 48)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        NonZeroUsize::new(48).unwrap(),
        NonZeroUsize::new(48).unwrap(),
        NonZeroUsize::new(48).unwrap(),
    )
    .unwrap();
    let frame = Frame::new([Some(plane), None, None]);
    let view = frame.as_view().unwrap();
    let output = analyse
        .analyse_frame(1, &view, Some(&view), None, None)
        .unwrap();
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    decoded.update(&output.vectors.block_data).unwrap();
    assert!(decoded.is_usable(0, 0));
    assert_eq!(output.analysis_data.level_count, 1);
    assert_eq!(decoded.get_block(0, 0).vector.sad, 0);
}

#[test]
fn analyse_rejects_a_raster_smaller_than_the_initial_block() {
    let (mut info, mut super_info) = yuv420p8_super_info();
    info.resolution.width = 39;
    super_info.height = NonZeroUsize::new(64).unwrap();
    let options = AnalyseOptions {
        overlap_x: Some(4),
        ..AnalyseOptions::default()
    };
    assert!(Analyse::new(info, super_info, options).is_err());
    info.resolution.width = 96;
    super_info.height = NonZeroUsize::new(3).unwrap();
    assert!(Analyse::new(info, super_info, options).is_err());
}

#[test]
fn single_level_analysis_with_reference_does_not_underflow() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            levels: Some(1),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();
    assert!(
        analyse
            .analyse_frame(1, &view, Some(&view), None, None)
            .unwrap()
            .vectors
            .validity
    );
}

#[test]
fn reference_frame_number_matches_forward_and_backward_modes() {
    let (info, super_info) = yuv420p8_super_info();
    let forward = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let backward = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            is_backward: true,
            ..AnalyseOptions::default()
        },
    )
    .unwrap();

    assert_eq!(forward.reference_frame_number(0), None);
    assert_eq!(forward.reference_frame_number(1), Some(0));
    assert_eq!(backward.reference_frame_number(8), Some(9));
    assert_eq!(backward.reference_frame_number(9), None);
}

#[test]
fn analyse_frame_without_reference_returns_default_vectors_and_analysis_data() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();

    let output = analyse.analyse_frame(0, &view, None, None, None).unwrap();

    assert_eq!(output.analysis_data, analyse.analysis_data());
    assert!(!output.vectors.validity);
}

#[test]
fn analyse_frame_with_reference_returns_valid_vectors() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();

    let output = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    assert_eq!(output.analysis_data, analyse.analysis_data());
    assert!(output.vectors.validity);
}

#[test]
fn generated_multilevel_vectors_decode_with_divided_and_normal_metadata() {
    for divide in [DivideMode::None, DivideMode::Original] {
        let (info, super_info) = yuv420p8_super_info();
        let analyse = Analyse::new(
            info,
            super_info,
            AnalyseOptions {
                divide_extra: Some(divide),
                ..AnalyseOptions::default()
            },
        )
        .unwrap();
        let frame = tiny_super_frame();
        let view = frame.as_view().unwrap();
        let output = analyse
            .analyse_frame(1, &view, Some(&view), Some(false), Some(false))
            .unwrap();
        assert!(output.analysis_data.level_count > 1);
        for data in [analyse.analysis_data(), output.analysis_data] {
            let mut decoded = FakeGroupOfPlanes::new(&data);
            decoded.update(&output.vectors.block_data).unwrap();
            assert!(decoded.is_usable(0, 0));
            for level in 0..data.level_count {
                let vector = decoded.get_block(level, 0).vector;
                assert_eq!((vector.x, vector.y, vector.sad), (0, 0, 0));
            }
        }
    }
}

#[test]
fn overlapping_divided_vectors_decode_using_declared_level_sizes() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            overlap_x: Some(4),
            overlap_y: Some(4),
            divide_extra: Some(DivideMode::Original),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();
    let output = analyse
        .analyse_frame(1, &view, Some(&view), Some(false), Some(false))
        .unwrap();
    let normal = analyse.analysis_data();
    assert_eq!((normal.blk_x.get(), normal.blk_y.get()), (159, 119));

    // Distinct valid records ensure a too-short skip cannot silently read the wrong level.
    let mut payload = output.vectors.block_data.to_vec();
    let mut offset = 8;
    for _ in 0..normal.level_count {
        offset += i32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) as usize;
    }
    let marker = MotionVector {
        x: -3,
        y: 5,
        sad: 123,
    };
    payload[offset + 4..offset + 4 + size_of::<MotionVector>()].copy_from_slice(marker.bytes());

    let mut nondivided = FakeGroupOfPlanes::new(&normal);
    nondivided.update(&payload).unwrap();
    assert!(nondivided.is_usable(0, 0));
    let normal_vector = nondivided.get_block(0, 0).vector;
    assert_eq!(
        (normal_vector.x, normal_vector.y, normal_vector.sad),
        (0, 0, 0)
    );

    let mut divided = FakeGroupOfPlanes::new(&output.analysis_data);
    divided.update(&payload).unwrap();
    assert!(divided.is_valid());
    let first = divided.get_block(0, 0).vector;
    let second = divided.get_block(0, 1).vector;
    assert_eq!((first.x, first.y, first.sad), (-3, 5, 123));
    assert_eq!((second.x, second.y, second.sad), (0, 0, 0));
}

#[test]
fn small_overlapping_divided_vectors_decode_when_coarse_grid_rounds_to_zero() {
    let (mut info, mut super_info) = yuv420p8_super_info();
    info.format.color_family = ColorFamily::Gray;
    info.format.sub_sampling_w = 0;
    info.format.sub_sampling_h = 0;
    info.resolution = Resolution {
        width: 96,
        height: 512,
    };
    super_info.height = NonZeroUsize::new(64).unwrap();
    super_info.pel = Subpel::Full;
    super_info.mode_yuv = MVPlaneSet::YPLANE;
    super_info.levels = 3;
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            blk_size_x: Some(16),
            blk_size_y: Some(16),
            overlap_x: Some(8),
            overlap_y: Some(8),
            levels: Some(3),
            divide_extra: Some(DivideMode::Original),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    assert_eq!(analyse.analysis_data().blk_x.get(), 7);
    assert_eq!(analyse.analysis_data().level_count, 3);
    let plane = FramePlane::new(
        vec![0u8; 96 * 512].into_boxed_slice(),
        NonZeroUsize::new(96).unwrap(),
        NonZeroUsize::new(512).unwrap(),
        NonZeroUsize::new(96).unwrap(),
    )
    .unwrap();
    let frame = Frame::new([Some(plane), None, None]);
    let view = frame.as_view().unwrap();
    let output = analyse
        .analyse_frame(1, &view, Some(&view), Some(false), Some(false))
        .unwrap();
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    decoded.update(&output.vectors.block_data).unwrap();
    assert!(decoded.is_usable(0, 0));
    assert_eq!(decoded.plane(3).blk_x.get(), 1);
    let vector = decoded.get_block(0, 0).vector;
    assert_eq!((vector.x, vector.y, vector.sad), (0, 0, 0));
}

#[test]
fn generated_boundary_fallback_decodes_for_both_divided_metadata_views() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            divide_extra: Some(DivideMode::Original),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();
    let output = analyse.analyse_frame(0, &view, None, None, None).unwrap();
    for data in [analyse.analysis_data(), output.analysis_data] {
        let mut decoded = FakeGroupOfPlanes::new(&data);
        decoded.update(&output.vectors.block_data).unwrap();
        assert!(!decoded.is_usable(u64::MAX, u64::MAX));
        for level in 0..data.level_count {
            let vector = decoded.get_block(level, 0).vector;
            assert_eq!((vector.x, vector.y), (0, 0));
            assert!(vector.sad > 0);
        }
    }
}

#[test]
fn incomplete_generated_vectors_invalidate_previously_decoded_data() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();
    let output = analyse
        .analyse_frame(1, &view, Some(&view), Some(false), Some(false))
        .unwrap();
    let data = &output.vectors.block_data;
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    for len in [0, 4, 7, 8, 9, 11, 12, data.len() - 1] {
        decoded.update(data).unwrap();
        assert!(decoded.is_usable(0, 0));
        let mut incomplete = data[..len].to_vec();
        if len >= 8 {
            incomplete[..4].copy_from_slice(&(len as i32).to_le_bytes());
        }
        assert!(decoded.update(&incomplete).is_err(), "length {len}");
        assert!(!decoded.is_usable(0, 0), "length {len}");
    }
    let first_size = i32::from_le_bytes(data[8..12].try_into().unwrap());
    let oversized =
        ((data.len() / size_of::<MotionVector>() + 1) * size_of::<MotionVector>() + 4) as i32;
    for size in [0i32, -1, 4, first_size + 1, oversized] {
        decoded.update(data).unwrap();
        let mut invalid = data.to_vec();
        invalid[8..12].copy_from_slice(&size.to_le_bytes());
        assert!(decoded.update(&invalid).is_err(), "level size {size}");
        assert!(!decoded.is_usable(0, 0), "level size {size}");
    }
}

#[test]
fn decoder_reads_signed_native_vector_fields_from_unaligned_levels() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let frame = tiny_super_frame();
    let view = frame.as_view().unwrap();
    let output = analyse
        .analyse_frame(1, &view, Some(&view), Some(false), Some(false))
        .unwrap();
    let mut data = output.vectors.block_data.to_vec();
    let expected = MotionVector {
        x: -7,
        y: 11,
        sad: 123_456_789,
    };
    let mut offset = 8;
    for _ in 0..output.analysis_data.level_count {
        let size = i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
        data[offset + 4..offset + 4 + size_of::<MotionVector>()].copy_from_slice(expected.bytes());
        offset += size;
    }
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    decoded.update(&data).unwrap();
    for level in 0..output.analysis_data.level_count {
        let vector = decoded.get_block(level, 0).vector;
        assert_eq!((vector.x, vector.y, vector.sad), (-7, 11, 123_456_789));
    }
}

#[test]
fn analyse_frame_with_reference_and_dct_returns_valid_vectors() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            dct_mode: Some(DctMode::Dct),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();

    let output = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    assert_eq!(output.analysis_data, analyse.analysis_data());
    assert!(output.vectors.validity);
}
