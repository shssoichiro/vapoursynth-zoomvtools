#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        analyse::{Analyse, AnalyseOptions, SuperClipInfo},
        recalculate::{Recalculate, RecalculateOptions},
    },
    frame::{Frame, FramePlane},
    params::{DctMode, DivideMode, MVPlaneSet, MotionFlags, SearchType, Subpel},
    util::Pixel,
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

fn thin_block_frames<T: Pixel>(value: T, chroma: bool) -> Frame<T> {
    let plane = |width, height| {
        FramePlane::new(
            vec![value; width * height].into_boxed_slice(),
            NonZeroUsize::new(width).unwrap(),
            NonZeroUsize::new(height).unwrap(),
            NonZeroUsize::new(width).unwrap(),
        )
        .unwrap()
    };
    Frame::new([
        Some(plane(48, 32)),
        chroma.then(|| plane(24, 16)),
        chroma.then(|| plane(24, 16)),
    ])
}

fn check_thin_block_render<T: Pixel>(
    info: VideoInfo,
    super_info: SuperClipInfo,
    src: &Frame<T>,
    reference: &Frame<T>,
    expected_sad: i64,
) {
    let options = AnalyseOptions {
        blk_size_x: Some(16),
        blk_size_y: Some(2),
        levels: Some(1),
        is_backward: true,
        ..AnalyseOptions::default()
    };
    let analyse = Analyse::new(info, super_info, options).unwrap();
    assert_eq!(analyse.reference_frame_number(2), Some(3));
    let src = src.as_view().unwrap();
    let reference = reference.as_view().unwrap();
    let analysed = analyse
        .analyse_frame(2, &src, Some(&reference), None, None)
        .unwrap();
    let mut decoded = FakeGroupOfPlanes::new(&analysed.analysis_data);
    decoded.update(&analysed.vectors.block_data).unwrap();
    assert!(decoded.is_valid());
    assert_eq!(
        (
            analysed.analysis_data.blk_x.get(),
            analysed.analysis_data.blk_y.get()
        ),
        (2, 8)
    );
    for i in 0..16 {
        assert_eq!(decoded.get_block(0, i).vector.sad, expected_sad);
    }

    let recalculate = Recalculate::new(
        info,
        super_info,
        analysed.analysis_data,
        RecalculateOptions {
            blk_size_x: Some(16),
            blk_size_y: Some(2),
            chroma: Some(info.format.color_family == ColorFamily::Yuv),
            th_sad: Some(0),
            ..RecalculateOptions::default()
        },
    )
    .unwrap();
    let output = recalculate
        .recalculate_frame(
            &src,
            Some(&reference),
            &analysed.vectors.block_data,
            None,
            None,
        )
        .unwrap();
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    decoded.update(&output.vectors.block_data).unwrap();
    assert!(decoded.is_valid());
    assert_eq!(
        (
            output.analysis_data.blk_x.get(),
            output.analysis_data.blk_y.get()
        ),
        (2, 8)
    );
    for i in 0..16 {
        assert_eq!(decoded.get_block(0, i).vector.sad, expected_sad);
    }

    for mode in [
        DctMode::Satd,
        DctMode::MixedSatdDct,
        DctMode::AdaptiveSatdMixed,
        DctMode::AdaptiveSatdDct,
        DctMode::MixedSadEqSatdDct,
        DctMode::AdaptiveSatdLuma,
    ] {
        let err = Analyse::new(
            info,
            super_info,
            AnalyseOptions {
                dct_mode: Some(mode),
                ..options
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("16x2"));
        let err = Recalculate::new(
            info,
            super_info,
            analysed.analysis_data,
            RecalculateOptions {
                blk_size_x: Some(16),
                blk_size_y: Some(2),
                dct_mode: Some(mode),
                ..RecalculateOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("16x2"));
    }
}

#[test]
fn thin_spatial_blocks_render_gray8_and_yuv420p10_and_reject_satd() {
    let (mut info, mut super_info) = gray8_super_info();
    info.resolution = Resolution {
        width: 48,
        height: 32,
    };
    info.num_frames = 5;
    super_info.height = NonZeroUsize::new(16).unwrap();
    super_info.hpad = 8;
    super_info.vpad = 8;
    super_info.pel = Subpel::Full;
    super_info.levels = 1;
    check_thin_block_render(
        info,
        super_info,
        &thin_block_frames(100u8, false),
        &thin_block_frames(90u8, false),
        320,
    );

    info.format.color_family = ColorFamily::Yuv;
    info.format.bits_per_sample = NonZeroU8::new(10).unwrap();
    info.format.bytes_per_sample = NonZeroU8::new(2).unwrap();
    info.format.sub_sampling_w = 1;
    info.format.sub_sampling_h = 1;
    super_info.mode_yuv = MVPlaneSet::YUVPLANES;
    check_thin_block_render(
        info,
        super_info,
        &thin_block_frames(400u16, true),
        &thin_block_frames(360u16, true),
        1920,
    );
}

fn gray_frame(width: usize, height: usize, value: u8) -> Frame<u8> {
    let plane = FramePlane::new(
        vec![value; width * height].into_boxed_slice(),
        NonZeroUsize::new(width).unwrap(),
        NonZeroUsize::new(height).unwrap(),
        NonZeroUsize::new(width).unwrap(),
    )
    .unwrap();
    Frame::new([Some(plane), None, None])
}

#[test]
fn recalculate_divides_single_block_row() {
    let (mut info, mut super_info) = gray8_super_info();
    info.resolution = Resolution {
        width: 64,
        height: 40,
    };
    super_info.height = NonZeroUsize::new(8).unwrap();
    super_info.pel = Subpel::Full;
    super_info.levels = 1;
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            levels: Some(1),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let src = gray_frame(64, 40, 100);
    let reference = gray_frame(64, 40, 90);
    let analysed = analyse
        .analyse_frame(
            1,
            &src.as_view().unwrap(),
            Some(&reference.as_view().unwrap()),
            None,
            None,
        )
        .unwrap();
    for divide in [DivideMode::Original, DivideMode::Median] {
        let recalculate = Recalculate::new(
            info,
            super_info,
            analysed.analysis_data,
            RecalculateOptions {
                chroma: Some(false),
                divide_extra: Some(divide),
                th_sad: Some(0),
                ..RecalculateOptions::default()
            },
        )
        .unwrap();
        let output = recalculate
            .recalculate_frame(
                &src.as_view().unwrap(),
                Some(&reference.as_view().unwrap()),
                &analysed.vectors.block_data,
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
fn recalculate_same_visible_raster_uses_new_extent_and_old_predictors() {
    let (mut info, mut super_info) = gray8_super_info();
    info.resolution = Resolution {
        width: 96,
        height: 96,
    };
    super_info.height = NonZeroUsize::new(64).unwrap();
    super_info.pel = Subpel::Full;
    super_info.levels = 1;
    let analyse = Analyse::new(
        info,
        super_info,
        AnalyseOptions {
            blk_size_x: Some(16),
            overlap_x: Some(8),
            levels: Some(1),
            ..AnalyseOptions::default()
        },
    )
    .unwrap();
    let old_src = gray_frame(96, 96, 100);
    let old_ref = gray_frame(96, 96, 90);
    let analysed = analyse
        .analyse_frame(
            1,
            &old_src.as_view().unwrap(),
            Some(&old_ref.as_view().unwrap()),
            None,
            None,
        )
        .unwrap();
    let mut refined_info = info;
    refined_info.resolution = Resolution {
        width: 92,
        height: 92,
    };
    let mut refined_super = super_info;
    refined_super.height = NonZeroUsize::new(60).unwrap();
    let options = RecalculateOptions {
        blk_size_x: Some(8),
        overlap_x: Some(4),
        chroma: Some(false),
        th_sad: Some(0),
        ..RecalculateOptions::default()
    };
    assert!(
        Recalculate::new(refined_info, refined_super, analysed.analysis_data, options).is_err()
    );
    let visible = Resolution {
        width: 60,
        height: 60,
    };
    let recalculate = Recalculate::new_with_visible_resolution(
        refined_info,
        refined_super,
        analysed.analysis_data,
        options,
        visible,
    )
    .unwrap();
    let src = gray_frame(92, 92, 100);
    let reference = gray_frame(92, 92, 90);
    let output = recalculate
        .recalculate_frame(
            &src.as_view().unwrap(),
            Some(&reference.as_view().unwrap()),
            &analysed.vectors.block_data,
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        (
            output.analysis_data.width.get(),
            output.analysis_data.height.get()
        ),
        (60, 60)
    );
    assert_eq!(
        (
            output.analysis_data.blk_x.get(),
            output.analysis_data.blk_y.get()
        ),
        (14, 14)
    );
    let mut decoded = FakeGroupOfPlanes::new(&output.analysis_data);
    decoded.update(&output.vectors.block_data).unwrap();
    assert!(decoded.is_valid());
    assert_eq!(decoded.get_block(0, 0).vector.sad, 640);
    let mut wider_info = refined_info;
    wider_info.resolution.width = 96;
    let wider = Recalculate::new_with_visible_resolution(
        wider_info,
        refined_super,
        analysed.analysis_data,
        options,
        Resolution {
            width: 62,
            height: 60,
        },
    )
    .unwrap();
    assert_eq!(
        (
            wider.analysis_data().blk_x.get(),
            wider.analysis_data().blk_y.get()
        ),
        (15, 14)
    );
    for invalid in [
        Resolution {
            width: 56,
            height: 60,
        },
        Resolution {
            width: 60,
            height: 56,
        },
        Resolution {
            width: 0,
            height: 60,
        },
        Resolution {
            width: 61,
            height: 60,
        },
    ] {
        assert!(
            Recalculate::new_with_visible_resolution(
                refined_info,
                refined_super,
                analysed.analysis_data,
                options,
                invalid
            )
            .is_err(),
            "{invalid:?}"
        );
    }
    let mut bad = analysed.analysis_data;
    bad.blk_x = NonZeroUsize::new(6).unwrap();
    assert!(
        Recalculate::new_with_visible_resolution(
            refined_info,
            refined_super,
            bad,
            options,
            visible
        )
        .is_err()
    );
}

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

fn gray8_super_info() -> (VideoInfo, SuperClipInfo) {
    let format = VideoFormat {
        color_family: ColorFamily::Gray,
        sample_type: SampleType::Integer,
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        bytes_per_sample: NonZeroU8::new(1).unwrap(),
        sub_sampling_w: 0,
        sub_sampling_h: 0,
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
        mode_yuv: MVPlaneSet::YPLANE,
        levels: 8,
    };
    (info, super_info)
}

fn sample_vectors_data(
    x_ratio_uv: NonZeroU8,
    y_ratio_uv: NonZeroU8,
    motion_flags: MotionFlags,
) -> MVAnalysisData {
    MVAnalysisData {
        blk_size_x: NonZeroUsize::new(8).unwrap(),
        blk_size_y: NonZeroUsize::new(8).unwrap(),
        pel: Subpel::Half,
        level_count: 1,
        delta_frame: 1,
        is_backward: false,
        motion_flags,
        width: NonZeroUsize::new(640).unwrap(),
        height: NonZeroUsize::new(480).unwrap(),
        overlap_x: 0,
        overlap_y: 0,
        blk_x: NonZeroUsize::new(80).unwrap(),
        blk_y: NonZeroUsize::new(60).unwrap(),
        bits_per_sample: NonZeroU8::new(8).unwrap(),
        y_ratio_uv,
        x_ratio_uv,
        h_padding: 16,
        v_padding: 16,
    }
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
fn recalculate_new_defaults_match_vapoursynth_filter_defaults() {
    let (info, super_info) = yuv420p8_super_info();

    let recalculate = Recalculate::new(
        info,
        super_info,
        sample_vectors_data(
            NonZeroU8::new(2).unwrap(),
            NonZeroU8::new(2).unwrap(),
            MotionFlags::USE_CHROMA_MOTION,
        ),
        RecalculateOptions::default(),
    )
    .unwrap();

    assert_eq!(recalculate.search_type(), SearchType::Hex2);
    assert_eq!(recalculate.search_param(), 2);
    assert_eq!(recalculate.lambda(), 1000);
    assert_eq!(recalculate.penalty_new(), 50);
    assert_eq!(recalculate.dct_mode(), crate::params::DctMode::Spatial);
    assert_eq!(recalculate.divide_extra(), DivideMode::None);
    assert!(recalculate.smooth());
    assert!(recalculate.meander());
    assert!(!recalculate.fields());

    let data = recalculate.analysis_data();
    assert_eq!(data.blk_size_x.get(), 8);
    assert_eq!(data.blk_size_y.get(), 8);
    assert_eq!(data.motion_flags, MotionFlags::USE_CHROMA_MOTION);
    assert_eq!(data.width.get(), 640);
    assert_eq!(data.height.get(), 480);
    assert!(recalculate.analysis_data_divided().is_none());
}

#[test]
fn recalculate_new_rejects_gray_when_chroma_requested() {
    let (info, super_info) = gray8_super_info();

    let err = Recalculate::new(
        info,
        super_info,
        sample_vectors_data(
            NonZeroU8::new(1).unwrap(),
            NonZeroU8::new(1).unwrap(),
            MotionFlags::empty(),
        ),
        RecalculateOptions {
            chroma: Some(true),
            ..RecalculateOptions::default()
        },
    )
    .unwrap_err();

    assert_eq!(
        err.to_string(),
        "Recalculate: super clip does not contain needed colour data."
    );
}

#[test]
fn recalculate_frame_with_divide_emits_divided_analysis_data() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let recalculate = Recalculate::new(
        info,
        super_info,
        analyse.analysis_data(),
        RecalculateOptions {
            divide_extra: Some(DivideMode::Original),
            ..RecalculateOptions::default()
        },
    )
    .unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();
    let analysed = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    let output = recalculate
        .recalculate_frame(
            &src_view,
            Some(&reference_view),
            &analysed.vectors.block_data,
            Some(false),
            Some(false),
        )
        .unwrap();

    assert_eq!(
        output.analysis_data,
        recalculate.analysis_data_divided().unwrap()
    );
}

#[test]
fn recalculate_frame_with_borrowed_views_returns_valid_vectors() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let recalculate = Recalculate::new(
        info,
        super_info,
        analyse.analysis_data(),
        RecalculateOptions::default(),
    )
    .unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();
    let analysed = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    let output = recalculate
        .recalculate_frame(
            &src_view,
            Some(&reference_view),
            &analysed.vectors.block_data,
            Some(false),
            Some(false),
        )
        .unwrap();

    assert_eq!(output.analysis_data, recalculate.analysis_data());
    assert!(output.vectors.validity);
}

#[test]
fn recalculate_frame_with_dct_returns_valid_vectors() {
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
    let recalculate = Recalculate::new(
        info,
        super_info,
        analyse.analysis_data(),
        RecalculateOptions {
            dct_mode: Some(DctMode::Dct),
            ..RecalculateOptions::default()
        },
    )
    .unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();
    let analysed = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    let output = recalculate
        .recalculate_frame(
            &src_view,
            Some(&reference_view),
            &analysed.vectors.block_data,
            Some(false),
            Some(false),
        )
        .unwrap();

    assert_eq!(output.analysis_data, recalculate.analysis_data());
    assert!(output.vectors.validity);
}

#[test]
fn recalculate_frame_without_reference_returns_default_vectors() {
    let (info, super_info) = yuv420p8_super_info();
    let analyse = Analyse::new(info, super_info, AnalyseOptions::default()).unwrap();
    let recalculate = Recalculate::new(
        info,
        super_info,
        analyse.analysis_data(),
        RecalculateOptions::default(),
    )
    .unwrap();
    let src = tiny_super_frame();
    let reference = tiny_super_frame();
    let src_view = src.as_view().unwrap();
    let reference_view = reference.as_view().unwrap();
    let analysed = analyse
        .analyse_frame(
            1,
            &src_view,
            Some(&reference_view),
            Some(false),
            Some(false),
        )
        .unwrap();

    let output = recalculate
        .recalculate_frame(
            &src_view,
            None,
            &analysed.vectors.block_data,
            Some(false),
            None,
        )
        .unwrap();

    assert_eq!(output.analysis_data, recalculate.analysis_data());
    assert!(!output.vectors.validity);
}
