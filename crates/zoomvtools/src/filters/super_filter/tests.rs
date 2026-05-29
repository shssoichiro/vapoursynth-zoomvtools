#![allow(clippy::unwrap_used, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use crate::{
    filters::analyse::SuperClipInfo,
    params::{MVPlaneSet, ReduceFilter, Subpel, SubpelMethod},
    video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
};

use super::{Super, SuperOptions};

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
        num_frames: 3,
    }
}

#[test]
fn super_reports_metadata_for_first_frame_props_without_chroma() {
    let super_filter = Super::new(
        gray8_info(32, 24),
        SuperOptions {
            hpad: 8,
            vpad: 4,
            pel: Subpel::Half,
            levels: 2,
            chroma: true,
            sharp: SubpelMethod::Wiener,
            rfilter: ReduceFilter::Bilinear,
        },
    )
    .unwrap();

    assert_eq!(
        super_filter.super_info(),
        SuperClipInfo {
            height: NonZeroUsize::new(24).unwrap(),
            hpad: 8,
            vpad: 4,
            pel: Subpel::Half,
            mode_yuv: MVPlaneSet::YPLANE,
            levels: 2,
        }
    );
}
