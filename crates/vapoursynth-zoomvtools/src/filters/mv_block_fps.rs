#[cfg(test)]
mod tests;

use std::num::NonZeroU8;

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};
use zoomvtools::{
    filters::block_fps::{BlockFPS as CoreBlockFPS, BlockFPSOptions},
    video::{
        ColorFamily as CoreColorFamily, Resolution as CoreResolution, SampleType as CoreSampleType,
    },
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{
        MVAnalysisData,
        fps_common::{
            blended_fallback, copy_with_duration_props, resolve_output_timing, set_duration_props,
            validate_fps_vector_pair,
        },
        mv_analyse::PROP_VECTORS,
        validation_common::{
            constant_super_resolution, read_super_clip_props,
            validate_non_negative_scene_thresholds, validate_standard_input,
        },
    },
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2},
    util::{FrameWindow, Pixel, frame_planes_mut, frame_view_from_vs, frame_window},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RenderPath {
    Copy {
        frame: usize,
    },
    Interpolate {
        current: usize,
        reference: usize,
        time256: i32,
    },
    FallbackCopy {
        frame: usize,
    },
    FallbackBlend {
        current: usize,
        reference: usize,
        time256: i32,
    },
}

pub(crate) fn select_render_path(
    window: FrameWindow,
    source_num_frames: usize,
    blend: bool,
    vectors_usable: bool,
) -> RenderPath {
    let last_source = source_num_frames.saturating_sub(1);
    let current = window.nleft.min(last_source);
    let reference = window.nright.min(last_source);

    if window.time256 == 0 {
        return RenderPath::Copy { frame: current };
    }
    if window.time256 == 256 {
        return RenderPath::Copy { frame: reference };
    }

    let in_range = window.nleft < source_num_frames && window.nright < source_num_frames;
    if in_range && vectors_usable {
        return RenderPath::Interpolate {
            current: window.nleft,
            reference: window.nright,
            time256: window.time256,
        };
    }

    if blend {
        RenderPath::FallbackBlend {
            current,
            reference,
            time256: window.time256,
        }
    } else {
        RenderPath::FallbackCopy { frame: current }
    }
}

pub(crate) const fn requires_vector_lookup(
    window: FrameWindow,
    source_num_frames: usize,
    _blend: bool,
) -> bool {
    window.time256 != 0
        && window.time256 != 256
        && window.nleft < source_num_frames
        && window.nright < source_num_frames
}

pub struct BlockFPS<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    source_num_frames: usize,
    super_clip: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    fa: u64,
    fb: u64,
    core: CoreBlockFPS,
}

impl<'core> BlockFPS<'core> {
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mode: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let mode = mode.unwrap_or(3);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        validate_non_negative_scene_thresholds(thscd1, thscd2, "BlockFPS")?;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0..=8).contains(&mode),
            "BlockFPS: mode must be between 0 and 8 (inclusive)."
        );
        ensure!(ml > 0.0, "BlockFPS: ml must be greater than 0.");

        let super_props = read_super_clip_props(&super_clip, "BlockFPS")?;
        let mvbw_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &mvbw, "BlockFPS", "mvbw",
        )?;
        let mvfw_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &mvfw, "BlockFPS", "mvfw",
        )?;
        validate_fps_vector_pair(&mvbw_data, &mvfw_data, &mut thscd1, &mut thscd2, "BlockFPS")?;

        let mut info = clip.info();
        let source_num_frames = info.num_frames;
        validate_standard_input(info, "BlockFPS")?;

        let source_fps = match info.framerate {
            Property::Constant(framerate)
                if framerate.numerator > 0 && framerate.denominator > 0 =>
            {
                framerate
            }
            _ => {
                bail!(
                    "BlockFPS: The input clip must have a frame rate. Invoke AssumeFPS if necessary."
                )
            }
        };

        let timing = resolve_output_timing(
            source_fps,
            source_num_frames,
            num.unwrap_or(25),
            den.unwrap_or(1),
            "BlockFPS",
        )?;
        info.framerate = Property::Constant(timing.framerate);
        info.num_frames = timing.num_frames;

        let core = CoreBlockFPS::new(
            core_video_info(info, "BlockFPS")?,
            core_resolution(constant_super_resolution(&super_clip, "BlockFPS")?),
            super_props.into(),
            mvbw_data,
            mvfw_data,
            BlockFPSOptions {
                mode: u8::try_from(mode).expect("mode range already validated"),
                ml,
            },
        )?;

        Ok(Self {
            node: clip,
            info,
            source_num_frames,
            super_clip,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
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
        tracing::instrument(skip_all, name = "mv_block_fps::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = usize::try_from(self.mvbw_data.delta_frame)
            .expect("delta_frame validated to be positive in constructor");
        let window = frame_window(n, self.fa, self.fb, off);

        if !requires_vector_lookup(window, self.source_num_frames, self.blend) {
            return match select_render_path(window, self.source_num_frames, self.blend, false) {
                RenderPath::Copy { frame } | RenderPath::FallbackCopy { frame } => {
                    let src = self
                        .node
                        .get_frame_filter(context, frame)
                        .expect("frame is present");
                    copy_with_duration_props(core, &src, self.info.framerate, "BlockFPS")
                }
                RenderPath::FallbackBlend {
                    current,
                    reference,
                    time256,
                } => {
                    let src = self
                        .node
                        .get_frame_filter(context, current)
                        .expect("frame is present");
                    let reference = self
                        .node
                        .get_frame_filter(context, reference)
                        .expect("frame is present");
                    blended_fallback::<T>(core, &src, &reference, self.info, "BlockFPS", time256)
                }
                RenderPath::Interpolate { .. } => {
                    unreachable!("vector lookup required for interpolate path")
                }
            };
        }

        let (usable_backward, usable_forward, fgop_b, fgop_f) = {
            let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
            let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);

            let mvf = self
                .mvfw
                .get_frame_filter(context, window.nright)
                .expect("frame is present");
            fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
            let usable_forward = fgop_f.is_usable(self.thscd1, self.thscd2);
            drop(mvf);

            let mvb = self
                .mvbw
                .get_frame_filter(context, window.nleft)
                .expect("frame is present");
            fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
            let usable_backward = fgop_b.is_usable(self.thscd1, self.thscd2);
            drop(mvb);

            (usable_backward, usable_forward, Some(fgop_b), Some(fgop_f))
        };

        let path = select_render_path(
            window,
            self.source_num_frames,
            self.blend,
            usable_backward && usable_forward,
        );

        match path {
            RenderPath::Copy { frame } | RenderPath::FallbackCopy { frame } => {
                let src = self
                    .node
                    .get_frame_filter(context, frame)
                    .expect("frame is present");
                copy_with_duration_props(core, &src, self.info.framerate, "BlockFPS")
            }
            RenderPath::FallbackBlend {
                current,
                reference,
                time256,
            } => {
                let src = self
                    .node
                    .get_frame_filter(context, current)
                    .expect("frame is present");
                let reference = self
                    .node
                    .get_frame_filter(context, reference)
                    .expect("frame is present");
                blended_fallback::<T>(core, &src, &reference, self.info, "BlockFPS", time256)
            }
            RenderPath::Interpolate {
                current,
                reference,
                time256,
            } => {
                let current_super = self
                    .super_clip
                    .get_frame_filter(context, current)
                    .expect("frame is present");
                let reference_super = self
                    .super_clip
                    .get_frame_filter(context, reference)
                    .expect("frame is present");
                let resolution = match self.info.resolution {
                    Property::Constant(resolution) => resolution,
                    Property::Variable => bail!("BlockFPS: variable resolution not supported"),
                };
                // SAFETY: the destination frame inherits format and resolution from validated
                // source frames, so allocating an uninitialized output frame is sound here.
                let mut dst = unsafe {
                    FrameRefMut::new_uninitialized(
                        core,
                        Some(&current_super),
                        self.info.format,
                        resolution,
                    )
                };
                let plane_count = self.info.format.plane_count();
                let current_view = frame_view_from_vs::<T>(&current_super, plane_count)?;
                let reference_view = frame_view_from_vs::<T>(&reference_super, plane_count)?;
                let output_pitch = (
                    std::num::NonZeroUsize::new(dst.stride(0) / size_of::<T>())
                        .expect("BlockFPS: Y destination stride must be non-zero"),
                    (plane_count > 1).then(|| {
                        std::num::NonZeroUsize::new(dst.stride(1) / size_of::<T>())
                            .expect("BlockFPS: U destination stride must be non-zero")
                    }),
                    (plane_count > 2).then(|| {
                        std::num::NonZeroUsize::new(dst.stride(2) / size_of::<T>())
                            .expect("BlockFPS: V destination stride must be non-zero")
                    }),
                );
                let mut output_planes = frame_planes_mut::<T>(&mut dst, plane_count)?;
                self.core.render_frame(
                    &current_view,
                    &reference_view,
                    &mut output_planes,
                    output_pitch,
                    fgop_b
                        .as_ref()
                        .expect("interpolate path requires backward vectors"),
                    fgop_f
                        .as_ref()
                        .expect("interpolate path requires forward vectors"),
                    time256,
                )?;
                set_duration_props(&mut dst, self.info.framerate, "BlockFPS")?;
                Ok(dst.into())
            }
        }
    }
}

const fn core_resolution(
    resolution: vapoursynth::video_info::Resolution,
) -> zoomvtools::video::Resolution {
    zoomvtools::video::Resolution {
        width: resolution.width,
        height: resolution.height,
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
        bail!("{filter_name}: input clip must be integer format");
    }

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family: match format.color_family() {
                vapoursynth::format::ColorFamily::Gray => CoreColorFamily::Gray,
                vapoursynth::format::ColorFamily::YUV => CoreColorFamily::Yuv,
                _ => bail!("{filter_name}: input clip must be GRAY, 420, 422, 440, or 444"),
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

impl<'core> Filter<'core> for BlockFPS<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        vec![self.info]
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
        let window = frame_window(n, self.fa, self.fb, off);

        if !requires_vector_lookup(window, self.source_num_frames, self.blend) {
            match select_render_path(window, self.source_num_frames, self.blend, false) {
                RenderPath::Copy { frame } | RenderPath::FallbackCopy { frame } => {
                    self.node.request_frame_filter(context, frame);
                }
                RenderPath::FallbackBlend {
                    current, reference, ..
                } => {
                    self.node.request_frame_filter(context, current);
                    self.node.request_frame_filter(context, reference);
                }
                RenderPath::Interpolate { .. } => {
                    unreachable!("vector lookup required for interpolate path")
                }
            }
            return Ok(None);
        }

        if let RenderPath::Interpolate {
            current, reference, ..
        } = select_render_path(window, self.source_num_frames, self.blend, true)
        {
            self.mvfw.request_frame_filter(context, reference);
            self.mvbw.request_frame_filter(context, current);
            self.super_clip.request_frame_filter(context, current);
            self.super_clip.request_frame_filter(context, reference);
            self.node.request_frame_filter(context, current);
            if self.blend {
                self.node.request_frame_filter(context, reference);
            }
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
            _ => bail!("BlockFPS: does not support clips greater than 16 bits"),
        })
    }
}
