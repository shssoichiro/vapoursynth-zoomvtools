#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    api::API,
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::Property,
    video_info::VideoInfo,
};
use zoomvtools::filters::compensate::{Compensate as CoreCompensate, CompensateOptions};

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
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, SceneChangeBehavior},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};

pub struct Compensate<'core> {
    info: VideoInfo<'core>,
    fields: bool,
    tff: Option<bool>,
    super_clip: Node<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    core: CoreCompensate,
}

impl<'core> Compensate<'core> {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "constructor signature matches the VapourSynth registration boundary"
    )]
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        vectors: Node<'core>,
        scbehavior: Option<i64>,
        thsad: Option<i64>,
        fields: Option<i64>,
        time: Option<f64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let info = clip.info();
        ensure!(
            thsad.is_none_or(|value| value >= 0),
            "Compensate: thsad must be non-negative."
        );
        validate_non_negative_scene_thresholds(thscd1, thscd2, "Compensate")?;
        let fields = fields.is_some_and(|value| value > 0);
        let tff = tff.map(|value| value > 0);
        let scene_change_behavior = match scbehavior {
            Some(value) => SceneChangeBehavior::try_from(value)?,
            None => SceneChangeBehavior::default(),
        };
        let super_info: zoomvtools::filters::analyse::SuperClipInfo =
            read_super_clip_props(&super_clip, "Compensate")?.into();
        let actual_super_width = constant_super_resolution(&super_clip, "Compensate")?.width;
        let vectors_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &vectors,
            "Compensate",
            "vectors",
        )?;
        let core = CoreCompensate::new(
            core_video_info(info, "Compensate")?,
            actual_super_width,
            super_info,
            vectors_data,
            CompensateOptions {
                scene_change_behavior,
                thsad: thsad.unwrap_or(10000) as u64,
                fields,
                time_percent: time.unwrap_or(100.0) as f32,
                thscd1: thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64),
                thscd2: thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64),
            },
        )?;

        Ok(Self {
            info,
            fields,
            tff,
            super_clip,
            vectors,
            vectors_data,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_compensate::get_frame_internal")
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
            .expect("frame is present");
        let mvs = self
            .vectors
            .get_frame_filter(context, n)
            .expect("vectors are present");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(mvs.props().get_data(PROP_VECTORS)?)?;
        drop(mvs);

        let nref = reference_frame_index(self.vectors_data, n);
        let reference_frame = usize::try_from(nref)
            .ok()
            .filter(|nref| *nref < self.info.num_frames)
            .map(|nref| {
                self.super_clip
                    .get_frame_filter(context, nref)
                    .expect("frame is present")
            });
        let field_shift = if self.fields && self.vectors_data.pel > crate::params::Subpel::Full {
            let current_top_field = read_top_field(
                &src,
                self.fields,
                self.tff,
                n,
                "Compensate: _Field property not found in input frame. Therefore, you must pass `tff` argument.",
            )?;
            let reference_top_field = reference_frame
                .as_ref()
                .map(|frame| {
                    read_top_field(
                        frame,
                        self.fields,
                        self.tff,
                        usize::try_from(nref).unwrap_or(n),
                        "Compensate: _Field property not found in input frame. Therefore, you must pass `tff` argument.",
                    )
                })
                .transpose()?
                .unwrap_or(current_top_field);
            self.core
                .field_shift(nref - n as isize, current_top_field, reference_top_field)
        } else {
            0
        };

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("Compensate: variable resolution not supported"),
        };
        // SAFETY: the destination frame inherits format and resolution from validated input
        // frames, so allocating an uninitialized output frame is sound here.
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let plane_count = self.info.format.plane_count();
        let current_view = frame_view_from_vs::<T>(&src, plane_count)?;
        let reference_view = reference_frame
            .as_ref()
            .map(|frame| frame_view_from_vs::<T>(frame, plane_count))
            .transpose()?;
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
            &current_view,
            reference_view.as_ref(),
            &mut output_planes,
            output_pitch,
            &fake_gop,
            field_shift,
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

const fn reference_frame_index(vectors_data: MVAnalysisData, n: usize) -> isize {
    if vectors_data.delta_frame > 0 {
        let offset = if vectors_data.is_backward { 1 } else { -1 } * vectors_data.delta_frame;
        n as isize + offset
    } else {
        -vectors_data.delta_frame
    }
}

fn read_top_field(
    frame: &FrameRef<'_>,
    fields: bool,
    tff: Option<bool>,
    n: usize,
    missing_message: &str,
) -> Result<bool> {
    if let Some(tff) = tff {
        return Ok((tff as usize ^ (n % 2)) > 0);
    }

    match frame.props().get_int("_Field") {
        Ok(field) => Ok(field > 0),
        Err(_) if fields => bail!("{missing_message}"),
        Err(_) => Ok(false),
    }
}

impl<'core> Filter<'core> for Compensate<'core> {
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
        self.vectors.request_frame_filter(context, n);
        self.super_clip.request_frame_filter(context, n);

        let nref = reference_frame_index(self.vectors_data, n);
        if let Ok(nref) = usize::try_from(nref)
            && nref < n
        {
            self.super_clip.request_frame_filter(context, nref);
        }
        if nref >= n as isize && nref < self.info.num_frames as isize {
            self.super_clip.request_frame_filter(context, nref as usize);
        }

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
            _ => bail!("Compensate: does not support clips greater than 16 bits"),
        })
    }
}
