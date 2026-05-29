#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use anyhow::{Result, bail, ensure};
use itertools::Itertools;
use smallvec::SmallVec;
use vapoursynth::{
    api::API,
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::Property,
    video_info::VideoInfo,
};
use zoomvtools::filters::degrain::{Degrain as CoreDegrain, DegrainOptions, MAX_REFS_SIZE};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        mv_analyse::PROP_VECTORS,
        validation_common::{
            constant_super_resolution, read_super_clip_props,
            validate_non_negative_scene_thresholds,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, PlaneSelection},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};

pub struct Degrain<'core, const RADIUS: usize> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    vectors: SmallVec<[Node<'core>; MAX_REFS_SIZE]>,
    vectors_data: SmallVec<[MVAnalysisData; MAX_REFS_SIZE]>,
    thscd1: u64,
    thscd2: u64,
    super_clip: Node<'core>,
    core: CoreDegrain<RADIUS>,
}

impl<'core, const RADIUS: usize> Degrain<'core, RADIUS> {
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: [Node<'core>; RADIUS],
        mvfw: [Node<'core>; RADIUS],
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let info = clip.info();
        ensure!(
            thsad.is_none_or(|value| value >= 0),
            "Degrain: thsad must be non-negative."
        );
        ensure!(
            thsadc.is_none_or(|value| value >= 0),
            "Degrain: thsadc must be non-negative."
        );
        ensure!(
            limit.is_none_or(|value| value >= 0),
            "Degrain: limit must be non-negative."
        );
        ensure!(
            limit.is_none_or(|value| value <= i64::from(u16::MAX)),
            "Degrain: limit must be at most 65535."
        );
        ensure!(
            limitc.is_none_or(|value| value >= 0),
            "Degrain: limitc must be non-negative."
        );
        ensure!(
            limitc.is_none_or(|value| value <= i64::from(u16::MAX)),
            "Degrain: limitc must be at most 65535."
        );
        validate_non_negative_scene_thresholds(thscd1, thscd2, "Degrain")?;
        let plane = match plane {
            Some(value) => PlaneSelection::try_from(value)?,
            None => PlaneSelection::default(),
        };
        let core_info = core_video_info(info, "Degrain")?;
        let vectors: SmallVec<[Node<'_>; MAX_REFS_SIZE]> =
            mvbw.into_iter().interleave(mvfw).collect();
        let mut vectors_data: SmallVec<[MVAnalysisData; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(vectors.len());
        for vector in &vectors {
            vectors_data.push(
                crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
                    vector, "Degrain", "vectors",
                )?,
            );
        }
        let mut scaled_thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut scaled_thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);
        semisafe::slice::get(&vectors_data, 0).scale_thscd(
            &mut scaled_thscd1,
            &mut scaled_thscd2,
            "Degrain",
        )?;
        let default_thsad = thsad.unwrap_or(400);
        let default_limit = ((1u32 << core_info.format.bits_per_sample.get()) - 1) as i64;
        let base_limit = limit.unwrap_or(default_limit);

        let super_info: zoomvtools::filters::analyse::SuperClipInfo =
            read_super_clip_props(&super_clip, "Degrain")?.into();
        let actual_super_width = constant_super_resolution(&super_clip, "Degrain")?.width;
        let core = CoreDegrain::<RADIUS>::new(
            core_info,
            actual_super_width,
            super_info,
            vectors_data.clone(),
            DegrainOptions {
                thsad: default_thsad as u64,
                thsad_chroma: thsadc.unwrap_or(default_thsad) as u64,
                plane,
                limit: base_limit as u16,
                limit_chroma: limitc.unwrap_or(base_limit) as u16,
                thscd1: thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64),
                thscd2: thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64),
            },
        )?;

        Ok(Self {
            node: clip,
            info,
            vectors,
            vectors_data,
            thscd1: scaled_thscd1,
            thscd2: scaled_thscd2,
            super_clip,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_degrain::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
            .get_frame_filter(context, n)
            .expect("frame is present");
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("Degrain: variable resolution not supported"),
        };
        // SAFETY: the destination frame inherits format and resolution from the validated source
        // frame, so allocating an uninitialized output frame is sound here.
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let plane_count = self.info.format.plane_count();
        let source_view = frame_view_from_vs::<T>(&src, plane_count)?;
        let mut fake_gops: SmallVec<[FakeGroupOfPlanes; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);
        let mut ref_frames: SmallVec<[Option<FrameRef<'_>>; MAX_REFS_SIZE]> =
            SmallVec::with_capacity(RADIUS * 2);

        for r in 0..(RADIUS * 2) {
            let frame = semisafe::slice::get(&self.vectors, r)
                .get_frame_filter(context, n)
                .expect("frame should exist");
            let mut fake_gop = FakeGroupOfPlanes::new(semisafe::slice::get(&self.vectors_data, r));
            fake_gop.update(frame.props().get_data(PROP_VECTORS)?)?;
            let is_usable = fake_gop.is_usable(self.thscd1, self.thscd2);
            if is_usable {
                let vector_data = semisafe::slice::get(&self.vectors_data, r);
                let offset = vector_data.delta_frame * if vector_data.is_backward { 1 } else { -1 };
                ref_frames.push(Some(
                    self.super_clip
                        .get_frame_filter(context, (n as isize + offset) as usize)
                        .expect("frame should exist"),
                ));
            } else {
                ref_frames.push(None);
            }
            fake_gops.push(fake_gop);
        }

        let ref_views: SmallVec<[Option<zoomvtools::frame::FrameView<'_, T>>; MAX_REFS_SIZE]> =
            ref_frames
                .iter()
                .map(|frame| {
                    frame
                        .as_ref()
                        .map(|frame| frame_view_from_vs::<T>(frame, plane_count))
                        .transpose()
                })
                .collect::<Result<_>>()?;
        let ref_view_refs: SmallVec<[Option<&zoomvtools::frame::FrameView<'_, T>>; MAX_REFS_SIZE]> =
            ref_views.iter().map(Option::as_ref).collect();
        let output_pitch = (
            NonZeroUsize::new(dest.stride(0) / size_of::<T>())
                .expect("VapourSynth luma stride cannot be zero"),
            (plane_count > 1).then(|| {
                NonZeroUsize::new(dest.stride(1) / size_of::<T>())
                    .expect("VapourSynth chroma U stride cannot be zero")
            }),
            (plane_count > 2).then(|| {
                NonZeroUsize::new(dest.stride(2) / size_of::<T>())
                    .expect("VapourSynth chroma V stride cannot be zero")
            }),
        );
        let mut output_planes = frame_planes_mut::<T>(&mut dest, plane_count)?;
        self.core.render_frame(
            &source_view,
            &mut output_planes,
            output_pitch,
            &fake_gops,
            &ref_view_refs,
        )?;

        Ok(dest.into())
    }
}

fn core_video_info<'core>(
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
    if format.bits_per_sample() > 16 {
        bail!("{filter_name}: input clip must be 8-16 bits");
    }
    if format.sample_type() != vapoursynth::format::SampleType::Integer {
        bail!("{filter_name}: input clip must be integer super_format");
    }
    let color_family = match format.color_family() {
        vapoursynth::format::ColorFamily::Gray => zoomvtools::video::ColorFamily::Gray,
        vapoursynth::format::ColorFamily::YUV => zoomvtools::video::ColorFamily::Yuv,
        _ => bail!("{filter_name}: input clip must be GRAY, 420, 422, 440, or 444"),
    };

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family,
            sample_type: zoomvtools::video::SampleType::Integer,
            bits_per_sample: std::num::NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: std::num::NonZeroU8::new(format.bytes_per_sample())
                .expect("VapourSynth byte size cannot be zero"),
            sub_sampling_w: format.sub_sampling_w(),
            sub_sampling_h: format.sub_sampling_h(),
        },
        resolution: zoomvtools::video::Resolution {
            width: resolution.width,
            height: resolution.height,
        },
        num_frames: info.num_frames,
    })
}

impl<'core, const RADIUS: usize> Filter<'core> for Degrain<'core, RADIUS> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        vec![self.info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> anyhow::Result<Option<FrameRef<'core>>> {
        for r in (0..(RADIUS * 2)).step_by(2) {
            semisafe::slice::get(&self.vectors, r).request_frame_filter(context, n);
            semisafe::slice::get(&self.vectors, r + 1).request_frame_filter(context, n);

            let n = n as isize;
            let off_b = semisafe::slice::get(&self.vectors_data, r).delta_frame;
            if n + off_b < self.info.num_frames as isize {
                self.super_clip
                    .request_frame_filter(context, (n + off_b) as usize);
            }

            let off_f = -semisafe::slice::get(&self.vectors_data, r + 1).delta_frame;
            if n + off_f >= 0 {
                self.super_clip
                    .request_frame_filter(context, (n + off_f) as usize);
            }
        }

        self.node.request_frame_filter(context, n);
        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> anyhow::Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Degrain: does not support clips greater than 16 bits"),
        })
    }
}
