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
use zoomvtools::filters::flow_inter::{
    FlowInter as CoreFlowInter, FlowInterExtraVectors as CoreFlowInterExtraVectors,
    FlowInterOptions,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        mv_analyse::PROP_VECTORS,
        validation_common::{
            SuperClipProps, constant_super_resolution, validate_non_negative_scene_thresholds,
            validate_standard_input, validate_vector_pair, validate_vector_super_geometry,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};

use super::mv_flow_shared::{finest_or_super, read_flow_super_props, read_flow_vector_pair_data};

pub struct FlowInter<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    core: CoreFlowInter,
}

impl<'core> FlowInter<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        time: Option<f64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let time = time.unwrap_or(50.0);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        validate_non_negative_scene_thresholds(thscd1, thscd2, "FlowInter")?;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0.0..=100.0).contains(&time),
            "FlowInter: time must be between 0 and 100 % (inclusive)."
        );
        ensure!(ml > 0.0, "FlowInter: ml must be greater than 0.");

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "FlowInter")?;
        let pair = read_flow_vector_pair_data(&mvbw, &mvfw, "FlowInter")?;
        let mvbw_data = pair.bw;
        let mvfw_data = pair.fw;

        validate_vector_pair(
            &mvbw_data,
            &mvfw_data,
            &mut thscd1,
            &mut thscd2,
            "FlowInter",
        )?;

        let finest = finest_or_super(api, core, super_clip, mvbw_data.pel)?;

        let info = clip.info();
        validate_standard_input(info, "FlowInter")?;

        let super_width = constant_super_resolution(super_clip, "FlowInter")?.width;
        let super_props = SuperClipProps::geometry_only(super_height, super_hpad, super_pel);
        validate_vector_super_geometry(&mvbw_data, &super_props, super_width, None, "FlowInter")?;

        let core = CoreFlowInter::new(
            core_video_info(info, "FlowInter")?,
            mvbw_data,
            mvfw_data,
            FlowInterOptions { time, ml },
        )?;

        Ok(Self {
            node: clip,
            info,
            finest,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            blend,
            thscd1,
            thscd2,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_flow_inter::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let future = n + self.mvbw_data.delta_frame as usize;

        if future >= self.info.num_frames {
            let src = self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present");
            if self.blend {
                let ref_ = self
                    .node
                    .get_frame_filter(context, self.info.num_frames - 1)
                    .expect("frame is present");
                return self.blended_fallback::<T>(core, &src, &ref_);
            }
            return Ok(src);
        }

        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);

        let mvf = self
            .mvfw
            .get_frame_filter(context, future)
            .expect("frame is present");
        fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
        let is_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvf);

        let mvb = self
            .mvbw
            .get_frame_filter(context, n)
            .expect("frame is present");
        fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
        let is_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvb);

        if !(is_usable_b && is_usable_f) {
            let src = self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present");
            if !self.blend {
                return Ok(src);
            }

            let ref_ = self
                .node
                .get_frame_filter(context, future.min(self.info.num_frames - 1))
                .expect("frame is present");
            return self.blended_fallback::<T>(core, &src, &ref_);
        }

        let src = self
            .finest
            .get_frame_filter(context, n)
            .expect("frame is present");
        let ref_ = self
            .finest
            .get_frame_filter(context, future)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowInter: variable resolution not supported"),
        };

        let mut extra_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut extra_b = FakeGroupOfPlanes::new(&self.mvbw_data);
        let extra_vectors = {
            let mvff = self
                .mvfw
                .get_frame_filter(context, n)
                .expect("frame is present");
            extra_f.update(mvff.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_f = extra_f.is_usable(self.thscd1, self.thscd2);
            drop(mvff);

            let mvbb = self
                .mvbw
                .get_frame_filter(context, future)
                .expect("frame is present");
            extra_b.update(mvbb.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_b = extra_b.is_usable(self.thscd1, self.thscd2);
            drop(mvbb);

            (extra_usable_b && extra_usable_f).then_some(CoreFlowInterExtraVectors {
                backward: &extra_b,
                forward: &extra_f,
            })
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let plane_count = self.info.format.plane_count();
        let backward_view = frame_view_from_vs::<T>(&ref_, plane_count)?;
        let forward_view = frame_view_from_vs::<T>(&src, plane_count)?;
        let output_pitch = vs_output_pitch::<T>(&dst, plane_count);
        let mut output_planes = frame_planes_mut::<T>(&mut dst, plane_count)?;
        self.core.render_frame(
            &backward_view,
            &forward_view,
            &mut output_planes,
            output_pitch,
            &fgop_b,
            &fgop_f,
            extra_vectors,
        )?;

        Ok(dst.into())
    }

    fn blended_fallback<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        src: &FrameRef<'core>,
        reference: &FrameRef<'core>,
    ) -> Result<FrameRef<'core>> {
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowInter: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(src), self.info.format, resolution)
        };

        let plane_count = self.info.format.plane_count();
        let current_view = frame_view_from_vs::<T>(src, plane_count)?;
        let future_view = frame_view_from_vs::<T>(reference, plane_count)?;
        let output_pitch = vs_output_pitch::<T>(&dst, plane_count);
        let mut output_planes = frame_planes_mut::<T>(&mut dst, plane_count)?;
        self.core.blend_frame(
            &current_view,
            &future_view,
            &mut output_planes,
            output_pitch,
        )?;

        Ok(dst.into())
    }
}

fn core_video_info<'core>(
    info: vapoursynth::video_info::VideoInfo<'core>,
    filter_name: &str,
) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        Property::Variable => {
            bail!("{filter_name}: variable resolution input clips are not supported")
        }
        Property::Constant(resolution) => resolution,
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

fn vs_output_pitch<T: Pixel>(
    frame: &FrameRefMut<'_>,
    plane_count: usize,
) -> crate::util::PlaneSizeTuple {
    (
        NonZeroUsize::new(frame.stride(0) / size_of::<T>())
            .expect("VapourSynth luma stride cannot be zero"),
        (plane_count > 1).then(|| {
            NonZeroUsize::new(frame.stride(1) / size_of::<T>())
                .expect("VapourSynth chroma U stride cannot be zero")
        }),
        (plane_count > 2).then(|| {
            NonZeroUsize::new(frame.stride(2) / size_of::<T>())
                .expect("VapourSynth chroma V stride cannot be zero")
        }),
    )
}

impl<'core> Filter<'core> for FlowInter<'core> {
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
        let future = n + self.mvbw_data.delta_frame as usize;

        // COMPAT: Match C request pattern so first-pass usability and fallback
        // paths request exact same frames in same stage.
        if future < self.info.num_frames {
            self.mvfw.request_frame_filter(context, n);
            self.mvfw.request_frame_filter(context, future);
            self.mvbw.request_frame_filter(context, n);
            self.mvbw.request_frame_filter(context, future);
            self.finest.request_frame_filter(context, n);
            self.finest.request_frame_filter(context, future);
        }

        self.node.request_frame_filter(context, n);
        self.node
            .request_frame_filter(context, future.min(self.info.num_frames - 1));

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
            _ => bail!("FlowInter: does not support clips greater than 16 bits"),
        })
    }
}
