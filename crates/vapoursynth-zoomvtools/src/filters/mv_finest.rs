#[cfg(feature = "bench")]
pub mod merge;
#[cfg(all(not(feature = "bench"), test))]
mod merge;
#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroU8};

use anyhow::{Result, bail};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::Property,
    video_info::{Resolution, VideoInfo},
};
use zoomvtools::{
    filters::{analyse::SuperClipInfo, finest::Finest as CoreFinest},
    video::{
        ColorFamily as CoreColorFamily, Resolution as CoreResolution, SampleType as CoreSampleType,
    },
};

use crate::{
    filters::validation_common::read_super_clip_props,
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};

pub struct Finest<'core> {
    super_clip: Node<'core>,
    info: VideoInfo<'core>,
    core: CoreFinest,
}

impl<'core> Finest<'core> {
    pub fn new(super_clip: Node<'core>) -> Result<Self> {
        let mut info = super_clip.info();
        let core = CoreFinest::new(core_video_info(info)?, super_clip_info(&super_clip)?)?;
        let output_resolution = core.output_resolution();

        info.resolution = Property::Constant(Resolution {
            width: output_resolution.width,
            height: output_resolution.height,
        });

        Ok(Self {
            super_clip,
            info,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_finest::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .super_clip
            .get_frame_filter(context, n)
            .expect("Finest: called get_frame_filter before request_frame_filter");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => unreachable!("Finest constructor rejects variable resolution"),
        };

        // SAFETY: output planes are fully initialized before returning.
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };
        let plane_count = self.info.format.plane_count();
        let src_view = frame_view_from_vs::<T>(&src, plane_count)?;
        let output_pitch = (
            std::num::NonZeroUsize::new(dest.stride(0) / size_of::<T>())
                .expect("Finest: Y destination stride must be non-zero"),
            (plane_count > 1).then(|| {
                std::num::NonZeroUsize::new(dest.stride(1) / size_of::<T>())
                    .expect("Finest: U destination stride must be non-zero")
            }),
            (plane_count > 2).then(|| {
                std::num::NonZeroUsize::new(dest.stride(2) / size_of::<T>())
                    .expect("Finest: V destination stride must be non-zero")
            }),
        );
        let mut output_planes = frame_planes_mut::<T>(&mut dest, plane_count)?;
        self.core
            .render_frame(&src_view, &mut output_planes, output_pitch)?;

        Ok(dest.into())
    }
}

fn super_clip_info<'core>(super_clip: &Node<'core>) -> Result<SuperClipInfo> {
    Ok(read_super_clip_props(super_clip, "Finest")?.into())
}

fn core_video_info<'core>(info: VideoInfo<'core>) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        Property::Constant(resolution) => resolution,
        Property::Variable => {
            bail!(
                "Finest: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            )
        }
    };
    let format = info.format;
    if format.bits_per_sample() > 16
        || format.sample_type() != SampleType::Integer
        || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
        || format.sub_sampling_w() > 1
        || format.sub_sampling_h() > 1
    {
        bail!(
            "Finest: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
        );
    }

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family: match format.color_family() {
                ColorFamily::Gray => CoreColorFamily::Gray,
                ColorFamily::YUV => CoreColorFamily::Yuv,
                _ => unreachable!("validated above"),
            },
            sample_type: CoreSampleType::Integer,
            bits_per_sample: NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: NonZeroU8::new(format.bytes_per_sample())
                .expect("VapourSynth byte size cannot be zero"),
            sub_sampling_w: format.sub_sampling_w(),
            sub_sampling_h: format.sub_sampling_h(),
        },
        resolution: CoreResolution {
            width: resolution.width,
            height: resolution.height,
        },
        num_frames: info.num_frames,
    })
}

impl<'core> Filter<'core> for Finest<'core> {
    fn video_info(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        let info = self.info;
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<Option<vapoursynth::prelude::FrameRef<'core>>, anyhow::Error> {
        self.super_clip.request_frame_filter(context, n);
        Ok(None)
    }

    fn get_frame(
        &self,
        _api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<vapoursynth::prelude::FrameRef<'core>, anyhow::Error> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Finest: does not support clips greater than 16 bits"),
        })
    }
}
