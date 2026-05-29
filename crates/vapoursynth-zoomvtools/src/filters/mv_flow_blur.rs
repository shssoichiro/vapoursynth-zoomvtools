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
            validate_standard_input, validate_vector_pair, validate_vector_super_geometry,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};
use zoomvtools::filters::flow_blur::{FlowBlur as CoreFlowBlur, FlowBlurOptions};

use super::mv_flow_shared::{finest_or_super, read_flow_super_props, read_flow_vector_pair_data};

pub struct FlowBlur<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    thscd1: u64,
    thscd2: u64,
    core: CoreFlowBlur,
}

impl<'core> FlowBlur<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        blur: Option<f64>,
        prec: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let blur = blur.unwrap_or(50.0);
        let prec = prec.unwrap_or(1);
        validate_non_negative_scene_thresholds(thscd1, thscd2, "FlowBlur")?;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0.0..=200.0).contains(&blur),
            "FlowBlur: blur must be between 0 and 200 % (inclusive)."
        );
        ensure!(prec >= 1, "FlowBlur: prec must be at least 1.");
        // RATIONALE: C forwards `opt` into `simpleInit`, but current Rust `SimpleResize`
        // chooses implementation internally and has no exposed optimization switch.

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "FlowBlur")?;
        let pair = read_flow_vector_pair_data(&mvbw, &mvfw, "FlowBlur")?;
        let mvbw_data = pair.bw;
        let mvfw_data = pair.fw;

        validate_vector_pair(&mvbw_data, &mvfw_data, &mut thscd1, &mut thscd2, "FlowBlur")?;

        let info = clip.info();
        validate_standard_input(info, "FlowBlur")?;

        let super_width = constant_super_resolution(super_clip, "FlowBlur")?.width;

        let super_props = SuperClipProps::geometry_only(super_height, super_hpad, super_pel);
        validate_vector_super_geometry(&mvbw_data, &super_props, super_width, None, "FlowBlur")?;

        let finest = finest_or_super(api, core, super_clip, mvbw_data.pel)?;
        let core = CoreFlowBlur::new(
            core_video_info(info, "FlowBlur")?,
            mvbw_data,
            mvfw_data,
            FlowBlurOptions {
                blur,
                prec: prec as i32,
            },
        )?;

        Ok(Self {
            node: clip,
            info,
            finest,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            thscd1,
            thscd2,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_flow_blur::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = self.mvbw_data.delta_frame;
        if !(n as isize - off >= 0 && n as isize + off < self.info.num_frames as isize) {
            return Ok(self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let mvfw = self
            .mvfw
            .get_frame_filter(context, n + off as usize)
            .expect("frame is present");
        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        fgop_f.update(mvfw.props().get_data(PROP_VECTORS)?)?;
        drop(mvfw);

        let mvbw = self
            .mvbw
            .get_frame_filter(context, n - off as usize)
            .expect("frame is present");
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);
        fgop_b.update(mvbw.props().get_data(PROP_VECTORS)?)?;
        drop(mvbw);

        if !self
            .core
            .vectors_are_usable(&fgop_b, &fgop_f, self.thscd1, self.thscd2)
        {
            return Ok(self
                .node
                .get_frame_filter(context, n)
                .expect("frame is present"));
        }

        let ref_ = self
            .finest
            .get_frame_filter(context, n)
            .expect("frame is present");
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowBlur: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&ref_), self.info.format, resolution)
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
            &fgop_b,
            &fgop_f,
        )?;

        Ok(dst.into())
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

impl<'core> Filter<'core> for FlowBlur<'core> {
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
        // integer offset of reference frame
        let off = self.mvbw_data.delta_frame;

        if n as isize - off >= 0 && n as isize + off < self.info.num_frames as isize {
            self.mvbw.request_frame_filter(context, n - off as usize);
            self.mvfw.request_frame_filter(context, n + off as usize);
        }

        self.finest.request_frame_filter(context, n);
        self.node.request_frame_filter(context, n);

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
            _ => bail!("FlowBlur: does not support clips greater than 16 bits"),
        })
    }
}
