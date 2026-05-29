#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use anyhow::{Result, bail, ensure};
use safefma::Fma;
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};
use zoomvtools::filters::flow_fps::{FlowFPS as CoreFlowFPS, FlowFPSOptions};
use zoomvtools::filters::flow_inter::FlowInterExtraVectors as CoreFlowInterExtraVectors;

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        fps_common::{
            blended_fallback, copy_with_duration_props, resolve_flow_fps_output_timing,
            set_duration_props, validate_fps_vector_pair,
        },
        mv_analyse::PROP_VECTORS,
        validation_common::{
            SuperClipProps, constant_super_resolution, validate_non_negative_scene_thresholds,
            validate_standard_input, validate_vector_super_geometry,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2},
    util::{FrameWindow, Pixel, frame_planes_mut, frame_view_from_vs},
};

use super::mv_flow_shared::{finest_or_super, read_flow_super_props, read_flow_vector_pair_data};

pub struct FlowFPS<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    source_num_frames: usize,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    maskmode: u8,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    fa: u64,
    fb: u64,
    core: CoreFlowFPS,
}

impl<'core> FlowFPS<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mask: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let maskmode = mask.unwrap_or(2);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        validate_non_negative_scene_thresholds(thscd1, thscd2, "FlowFPS")?;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0..=2).contains(&maskmode),
            "FlowFPS: mask must be 0, 1, or 2."
        );
        ensure!(ml > 0.0, "FlowFPS: ml must be greater than 0.");

        let (super_height, super_hpad, super_pel) = read_flow_super_props(super_clip, "FlowFPS")?;
        let pair = read_flow_vector_pair_data(&mvbw, &mvfw, "FlowFPS")?;
        let mvbw_data = pair.bw;
        let mvfw_data = pair.fw;

        validate_fps_vector_pair(&mvbw_data, &mvfw_data, &mut thscd1, &mut thscd2, "FlowFPS")?;

        let finest = finest_or_super(api, core, super_clip, mvbw_data.pel)?;

        let mut info = clip.info();
        let source_num_frames = info.num_frames;
        let resolution = validate_standard_input(info, "FlowFPS")?;

        let source_fps = match info.framerate {
            Property::Constant(framerate)
                if framerate.numerator > 0 && framerate.denominator > 0 =>
            {
                framerate
            }
            _ => {
                bail!(
                    "FlowFPS: The input clip must have a frame rate. Invoke AssumeFPS if necessary."
                )
            }
        };

        let timing = resolve_flow_fps_output_timing(
            source_fps,
            source_num_frames,
            num.unwrap_or(25),
            den.unwrap_or(1),
            "FlowFPS",
        )?;

        info.framerate = Property::Constant(timing.framerate);
        info.num_frames = timing.num_frames;

        ensure!(
            mvbw_data.width.get() == resolution.width
                && mvbw_data.height.get() == resolution.height,
            "FlowFPS: inconsistent source and vector frame size."
        );

        let super_resolution = constant_super_resolution(super_clip, "FlowFPS")?;
        let super_width = super_resolution.width;
        let super_props = SuperClipProps::geometry_only(super_height, super_hpad, super_pel);
        validate_vector_super_geometry(
            &mvbw_data,
            &super_props,
            super_width,
            Some((resolution.width, resolution.height)),
            "FlowFPS",
        )?;

        ensure!(
            mvbw_data.width.get() + mvbw_data.h_padding * 2 == super_width
                && mvbw_data.height.get() + mvbw_data.v_padding * 2 <= super_resolution.height,
            "FlowFPS: inconsistent clips frame size! Incomprehensible error messages are the best, right?"
        );

        let core = CoreFlowFPS::new(
            core_video_info(info, "FlowFPS")?,
            mvbw_data,
            mvfw_data,
            FlowFPSOptions {
                mask_mode: u8::try_from(maskmode).expect("mask range already validated"),
                ml,
            },
        )?;

        Ok(Self {
            node: clip,
            info,
            source_num_frames,
            finest,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            maskmode: u8::try_from(maskmode).expect("mask range already validated"),
            blend,
            thscd1,
            thscd2,
            fa: timing.fa,
            fb: timing.fb,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_flow_fps::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = usize::try_from(self.mvbw_data.delta_frame)
            .expect("delta_frame validated to be positive in constructor");
        let window = flow_fps_frame_window(n, self.fa, self.fb, off);
        let last_source = self.source_num_frames.saturating_sub(1);
        let left_clamped = window.nleft.min(last_source);
        let right_clamped = window.nright.min(last_source);

        if window.time256 == 0 {
            let src = self
                .node
                .get_frame_filter(context, left_clamped)
                .expect("frame is present");
            return copy_with_duration_props(core, &src, self.info.framerate, "FlowFPS");
        }

        if window.time256 == 256 {
            let src = self
                .node
                .get_frame_filter(context, right_clamped)
                .expect("frame is present");
            return copy_with_duration_props(core, &src, self.info.framerate, "FlowFPS");
        }

        let in_range =
            window.nleft < self.source_num_frames && window.nright < self.source_num_frames;

        if !in_range {
            let src = self
                .node
                .get_frame_filter(context, left_clamped)
                .expect("frame is present");
            if !self.blend {
                return copy_with_duration_props(core, &src, self.info.framerate, "FlowFPS");
            }

            let reference = self
                .node
                .get_frame_filter(context, right_clamped)
                .expect("frame is present");
            return blended_fallback::<T>(
                core,
                &src,
                &reference,
                self.info,
                "FlowFPS",
                window.time256,
            );
        }

        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);

        let mvf = self
            .mvfw
            .get_frame_filter(context, window.nright)
            .expect("frame is present");
        fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
        let is_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvf);

        let mvb = self
            .mvbw
            .get_frame_filter(context, window.nleft)
            .expect("frame is present");
        fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
        let is_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvb);

        if !(is_usable_b && is_usable_f) {
            let src = self
                .node
                .get_frame_filter(context, left_clamped)
                .expect("frame is present");
            if !self.blend {
                return copy_with_duration_props(core, &src, self.info.framerate, "FlowFPS");
            }

            let reference = self
                .node
                .get_frame_filter(context, right_clamped)
                .expect("frame is present");
            return blended_fallback::<T>(
                core,
                &src,
                &reference,
                self.info,
                "FlowFPS",
                window.time256,
            );
        }

        let src = self
            .finest
            .get_frame_filter(context, window.nleft)
            .expect("frame is present");
        let reference = self
            .finest
            .get_frame_filter(context, window.nright)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowFPS: variable resolution not supported"),
        };

        let mut extra_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut extra_b = FakeGroupOfPlanes::new(&self.mvbw_data);
        let extra_vectors = if self.maskmode == 2 {
            let mvff = self
                .mvfw
                .get_frame_filter(context, window.nleft)
                .expect("frame is present");
            extra_f.update(mvff.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_f = extra_f.is_usable(self.thscd1, self.thscd2);
            drop(mvff);

            let mvbb = self
                .mvbw
                .get_frame_filter(context, window.nright)
                .expect("frame is present");
            extra_b.update(mvbb.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_b = extra_b.is_usable(self.thscd1, self.thscd2);
            drop(mvbb);

            (extra_usable_b && extra_usable_f).then_some(CoreFlowInterExtraVectors {
                backward: &extra_b,
                forward: &extra_f,
            })
        } else {
            None
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let plane_count = self.info.format.plane_count();
        let backward_view = frame_view_from_vs::<T>(&reference, plane_count)?;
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
            window.time256,
        )?;

        set_duration_props(&mut dst, self.info.framerate, "FlowFPS")?;
        Ok(dst.into())
    }
}

#[must_use]
#[inline]
fn flow_fps_frame_window(n: usize, fa: u64, fb: u64, off: usize) -> FrameWindow {
    let nleft = (u128::from(n as u64) * u128::from(fa) / u128::from(fb)) as usize;
    let scaled = (n as f64) * fa as f64 / fb as f64;
    let mut time256 = (scaled - nleft as f64).fma(256.0, 0.5) as i32;
    if off > 1 {
        time256 /= off as i32;
    }

    FrameWindow {
        nleft,
        nright: nleft + off,
        time256,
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

impl<'core> Filter<'core> for FlowFPS<'core> {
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
        let off = usize::try_from(self.mvbw_data.delta_frame)
            .expect("delta_frame validated to be positive in constructor");
        let window = flow_fps_frame_window(n, self.fa, self.fb, off);
        let last_source = self.source_num_frames.saturating_sub(1);

        if window.time256 == 0 {
            self.node
                .request_frame_filter(context, window.nleft.min(last_source));
            return Ok(None);
        }

        if window.time256 == 256 {
            self.node
                .request_frame_filter(context, window.nright.min(last_source));
            return Ok(None);
        }

        if window.nleft < self.source_num_frames && window.nright < self.source_num_frames {
            if self.maskmode == 2 {
                self.mvfw.request_frame_filter(context, window.nleft);
            }
            self.mvfw.request_frame_filter(context, window.nright);
            self.mvbw.request_frame_filter(context, window.nleft);
            if self.maskmode == 2 {
                self.mvbw.request_frame_filter(context, window.nright);
            }

            self.finest.request_frame_filter(context, window.nleft);
            self.finest.request_frame_filter(context, window.nright);
        }

        self.node
            .request_frame_filter(context, window.nleft.min(last_source));
        if self.blend {
            self.node
                .request_frame_filter(context, window.nright.min(last_source));
        }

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
            _ => bail!("FlowFPS: does not support clips greater than 16 bits"),
        })
    }
}
