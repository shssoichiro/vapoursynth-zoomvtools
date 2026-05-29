#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        mv_analyse::PROP_VECTORS,
        validation_common::{
            SuperClipProps, constant_super_resolution, validate_non_negative_scene_thresholds,
            validate_standard_input, validate_vector_super_geometry,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, Subpel},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};
use zoomvtools::filters::flow::{Flow as CoreFlow, FlowMode as CoreFlowMode, FlowOptions};

use super::mv_flow_shared::{finest_or_super, read_flow_super_props, read_flow_vector_data};

pub struct Flow<'core> {
    clip: Node<'core>,
    info: VideoInfo<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    finest: Node<'core>,
    fields: bool,
    thscd1: u64,
    thscd2: u64,
    tff: Option<bool>,
    core: CoreFlow,
}

impl<'core> Flow<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        vectors: Node<'core>,
        time: Option<f64>,
        mode: Option<i64>,
        fields: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let time = time.unwrap_or(100.0);
        let mode = mode.map_or(Ok(CoreFlowMode::Fetch), parse_mode)?;
        let fields = fields.is_some_and(|value| value > 0);
        validate_non_negative_scene_thresholds(thscd1, thscd2, "Flow")?;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);
        let tff = tff.map(|value| value > 0);

        ensure!(
            (0.0..=100.0).contains(&time),
            "Flow: time must be between 0.0 and 100.0 (inclusive)."
        );

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "Flow")?;
        let vectors_data = read_flow_vector_data(&vectors, "Flow", "vectors")?;
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "Flow")?;

        let super_width = constant_super_resolution(super_clip, "Flow")?.width;
        let finest = finest_or_super(api, core, super_clip, vectors_data.pel)?;

        let info = clip.info();
        validate_standard_input(info, "Flow")?;

        let super_props = SuperClipProps::geometry_only(super_height, super_hpad, super_pel);
        validate_vector_super_geometry(&vectors_data, &super_props, super_width, None, "Flow")?;
        let core = CoreFlow::new(
            core_video_info(info, "Flow")?,
            vectors_data,
            FlowOptions { time, mode },
        )?;

        Ok(Self {
            clip,
            info,
            vectors,
            vectors_data,
            finest,
            fields,
            thscd1,
            thscd2,
            tff,
            core,
        })
    }

    const fn nref(&self, n: usize) -> isize {
        let offset = self.vectors_data.delta_frame;
        if offset > 0 {
            if self.vectors_data.is_backward {
                n as isize + offset
            } else {
                n as isize - offset
            }
        } else {
            -offset
        }
    }

    fn resolve_field_shift(
        &self,
        n: usize,
        nref: isize,
        src: &FrameRef<'core>,
        ref_: &FrameRef<'core>,
    ) -> Result<i16> {
        if !(self.fields && self.vectors_data.pel > Subpel::Full && ((nref - n as isize) % 2 != 0))
        {
            return Ok(0);
        }

        let mut src_top_field = match src.props().get_int("_Field") {
            Ok(field) => field > 0,
            Err(_) if self.tff.is_none() => {
                bail!(
                    "Flow: _Field property not found in super frame. Therefore, you must pass `tff` argument."
                )
            }
            Err(_) => false,
        };
        if let Some(tff) = self.tff {
            src_top_field = ((if tff { 1_usize } else { 0 }) ^ (n % 2)) > 0;
        }

        let mut ref_top_field = match ref_.props().get_int("_Field") {
            Ok(field) => field > 0,
            Err(_) if self.tff.is_none() => {
                bail!(
                    "Flow: _Field property not found in super frame. Therefore, you must pass `tff` argument."
                )
            }
            Err(_) => false,
        };
        if let Some(tff) = self.tff {
            ref_top_field = ((if tff { 1_isize } else { 0 }) ^ (nref % 2)) > 0;
        }

        Ok(if src_top_field && !ref_top_field {
            self.vectors_data.pel as i16 / 2
        } else if ref_top_field && !src_top_field {
            -(self.vectors_data.pel as i16 / 2)
        } else {
            0
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_flow::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let nref = self.nref(n);

        let vectors = self
            .vectors
            .get_frame_filter(context, n)
            .expect("frame is present");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(vectors.props().get_data(PROP_VECTORS)?)?;
        drop(vectors);

        if !self
            .core
            .vectors_are_usable(&fake_gop, self.thscd1, self.thscd2)
        {
            return Ok(self
                .clip
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let nref_usize = usize::try_from(nref).expect("usable vectors imply in-range ref frame");
        let ref_ = self
            .finest
            .get_frame_filter(context, nref_usize)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("Flow: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&ref_), self.info.format, resolution)
        };

        let field_shift = if self.fields && self.vectors_data.pel > Subpel::Full {
            let src = self
                .finest
                .get_frame_filter(context, n)
                .expect("frame is present");
            let shift = self.resolve_field_shift(n, nref, &src, &ref_)?;
            drop(src);
            shift
        } else {
            0
        };

        let plane_count = self.info.format.plane_count();
        let reference_view = frame_view_from_vs::<T>(&ref_, plane_count)?;
        let output_pitch = (
            NonZeroUsize::new(dst.stride(0) / size_of::<T>())
                .expect("VapourSynth luma stride cannot be zero"),
            (plane_count > 1).then(|| {
                NonZeroUsize::new(dst.stride(1) / size_of::<T>())
                    .expect("VapourSynth chroma U stride cannot be zero")
            }),
            (plane_count > 2).then(|| {
                NonZeroUsize::new(dst.stride(2) / size_of::<T>())
                    .expect("VapourSynth chroma V stride cannot be zero")
            }),
        );
        let mut output_planes = frame_planes_mut::<T>(&mut dst, plane_count)?;
        self.core.render_frame(
            &reference_view,
            &mut output_planes,
            output_pitch,
            &fake_gop,
            field_shift,
        )?;

        Ok(dst.into())
    }
}

fn parse_mode(value: i64) -> Result<CoreFlowMode> {
    match value {
        0 => Ok(CoreFlowMode::Fetch),
        1 => Ok(CoreFlowMode::Shift),
        _ => bail!("Flow: mode must be 0 or 1."),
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

impl<'core> Filter<'core> for Flow<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        let info = self.info;
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        let nref = self.nref(n);

        self.vectors.request_frame_filter(context, n);

        if let Ok(nref) = usize::try_from(nref)
            && nref < self.info.num_frames
        {
            if n < nref {
                self.clip.request_frame_filter(context, n);
                self.finest.request_frame_filter(context, n);
                self.finest.request_frame_filter(context, nref);
            } else {
                // reverse order
                self.finest.request_frame_filter(context, nref);
                self.finest.request_frame_filter(context, n);
                self.clip.request_frame_filter(context, n);
            }
        }

        self.clip.request_frame_filter(context, n);

        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Flow: does not support clips greater than 16 bits"),
        })
    }
}
