#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, FormatID, PresetFormat, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::Filter,
    prelude::Property,
    video_info::{Resolution, VideoInfo},
};
use zoomvtools::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::mask::{Mask as CoreMask, MaskOptions},
    params::MaskKind,
    video::{
        ColorFamily as CoreColorFamily, Resolution as CoreResolution, SampleType as CoreSampleType,
    },
};

use crate::{
    filters::{
        MVAnalysisData, mv_analyse::PROP_VECTORS,
        validation_common::validate_non_negative_scene_thresholds,
    },
    util::{frame_planes_mut, frame_view_from_vs},
};

pub struct Mask<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    source_plane_count: usize,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    core: CoreMask,
}

impl<'core> Mask<'core> {
    pub fn new(
        core: CoreRef<'core>,
        clip: Node<'core>,
        vectors: Node<'core>,
        ml: Option<f64>,
        gamma: Option<f64>,
        kind: Option<i64>,
        time: Option<f64>,
        ysc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let ml = ml.unwrap_or(100.0);
        ensure!(ml > 0.0, "Mask: ml must be greater than 0.");
        validate_non_negative_scene_thresholds(thscd1, thscd2, "Mask")?;
        let vectors_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &vectors, "Mask", "vectors",
        )?;

        let clip_info = clip.info();
        let (mut info, source_plane_count) = adapt_output_info(core, clip_info)?;
        let info_for_core = clip_info_to_core(info, "Mask")?;

        let core = CoreMask::new(
            info_for_core,
            vectors_data,
            MaskOptions {
                ml: ml as f32,
                gamma: gamma.unwrap_or(1.0) as f32,
                kind: kind
                    .map(MaskKind::try_from)
                    .transpose()?
                    .unwrap_or_default(),
                time: time.unwrap_or(100.0),
                scene_change_value: ysc.unwrap_or(0) as i32,
            },
            thscd1.map(|value| value as u64),
            thscd2.map(|value| value as u64),
        )?;
        let output_resolution = core.output_resolution();
        info.resolution = Property::Constant(Resolution {
            width: output_resolution.width,
            height: output_resolution.height,
        });

        Ok(Self {
            node: clip,
            info,
            source_plane_count,
            vectors,
            vectors_data,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_mask::get_frame_internal")
    )]
    fn get_frame_internal(
        &self,
        core: CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
            .get_frame_filter(context, n)
            .expect("frame should exist");
        // SAFETY: the core mask implementation fills every output plane before the frame returns.
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(
                core,
                Some(&src),
                self.info.format,
                match self.info.resolution {
                    Property::Constant(resolution) => resolution,
                    Property::Variable => bail!("Mask: variable resolution not supported"),
                },
            )
        };

        let vectors = self
            .vectors
            .get_frame_filter(context, n)
            .expect("vectors should exist");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(vectors.props().get_data(PROP_VECTORS)?)?;
        drop(vectors);

        let source_view = frame_view_from_vs::<u8>(&src, self.source_plane_count)?;
        let output_plane_count = self.info.format.plane_count();
        let output_pitch = (
            std::num::NonZeroUsize::new(dest.stride(0))
                .expect("VapourSynth luma stride cannot be zero"),
            (output_plane_count > 1).then(|| {
                std::num::NonZeroUsize::new(dest.stride(1))
                    .expect("VapourSynth chroma U stride cannot be zero")
            }),
            (output_plane_count > 2).then(|| {
                std::num::NonZeroUsize::new(dest.stride(2))
                    .expect("VapourSynth chroma V stride cannot be zero")
            }),
        );
        let mut output_planes = frame_planes_mut::<u8>(&mut dest, output_plane_count)?;
        self.core
            .render_frame(&source_view, &mut output_planes, output_pitch, &fake_gop)?;

        Ok(dest.into())
    }
}

fn adapt_output_info<'core>(
    core: CoreRef<'core>,
    info: vapoursynth::video_info::VideoInfo<'core>,
) -> Result<(vapoursynth::video_info::VideoInfo<'core>, usize)> {
    let format = info.format;
    if format.bits_per_sample() > 8
        || format.sample_type() != SampleType::Integer
        || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
        || format.sub_sampling_w() > 1
        || format.sub_sampling_h() > 1
    {
        bail!(
            "Mask: input clip must be GRAY8, YUV420P8, YUV422P8, YUV440P8, or YUV444P8, with constant dimensions."
        );
    }

    let source_plane_count = format.plane_count();
    let mut adapted = info;
    if adapted.format.color_family() == ColorFamily::Gray {
        adapted.format = core
            .get_format(FormatID::from(PresetFormat::YUV444P8))
            .expect("format specified by const should exist");
    }

    Ok((adapted, source_plane_count))
}

fn clip_info_to_core<'core>(
    info: vapoursynth::video_info::VideoInfo<'core>,
    filter_name: &str,
) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        vapoursynth::prelude::Property::Variable => {
            bail!("{filter_name}: variable resolution input clips are not supported")
        }
        vapoursynth::prelude::Property::Constant(resolution) => resolution,
    };
    let format = info.format;

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family: match format.color_family() {
                ColorFamily::Gray => CoreColorFamily::Gray,
                ColorFamily::YUV => CoreColorFamily::Yuv,
                _ => bail!(
                    "{filter_name}: input clip must be GRAY8, YUV420P8, YUV422P8, YUV440P8, or YUV444P8, with constant dimensions."
                ),
            },
            sample_type: CoreSampleType::Integer,
            bits_per_sample: std::num::NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: std::num::NonZeroU8::new(format.bytes_per_sample())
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

impl<'core> Filter<'core> for Mask<'core> {
    fn video_info(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        vec![self.info]
    }

    fn get_frame_initial(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<Option<vapoursynth::prelude::FrameRef<'core>>, anyhow::Error> {
        self.node.request_frame_filter(context, n);
        self.vectors.request_frame_filter(context, n);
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
            1 => self.get_frame_internal(core, context, n),
            _ => bail!("Mask: does not support clips greater than 8 bits"),
        })
    }
}
