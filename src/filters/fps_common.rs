#[cfg(test)]
mod tests;

use std::mem::size_of;

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    prelude::Property,
    video_info::{Framerate as VsFramerate, VideoInfo},
};
use zoomvtools::video::Framerate;

use crate::{
    filters::{MVAnalysisData, validation_common::validate_vector_pair},
    util::{
        Pixel, blend_plane, output_num_frames, plane_with_padding, plane_with_padding_mut,
        reduce_fraction, resolve_target_fps,
    },
};

pub(crate) struct OutputTiming {
    pub(crate) framerate: VsFramerate,
    pub(crate) num_frames: usize,
    pub(crate) fa: u64,
    pub(crate) fb: u64,
}

pub(crate) fn validate_fps_vector_pair(
    mvbw_data: &MVAnalysisData,
    mvfw_data: &MVAnalysisData,
    thscd1: &mut u64,
    thscd2: &mut u64,
    filter_name: &str,
) -> Result<()> {
    validate_vector_pair(mvbw_data, mvfw_data, thscd1, thscd2, filter_name)
}

pub(crate) fn resolve_output_timing(
    source_fps: VsFramerate,
    source_num_frames: usize,
    requested_num: i64,
    requested_den: i64,
    filter_name: &str,
) -> Result<OutputTiming> {
    let (target_num, target_den) = resolve_target_fps(
        Framerate {
            numerator: source_fps.numerator,
            denominator: source_fps.denominator,
        },
        requested_num,
        requested_den,
    )?;
    let fa = target_den
        .checked_mul(source_fps.numerator)
        .ok_or_else(|| anyhow!("{filter_name}: fps ratio overflow."))?;
    let fb = target_num
        .checked_mul(source_fps.denominator)
        .ok_or_else(|| anyhow!("{filter_name}: fps ratio overflow."))?;
    let (fa, fb) = reduce_fraction(fa, fb);

    Ok(OutputTiming {
        framerate: VsFramerate {
            numerator: target_num,
            denominator: target_den,
        },
        num_frames: output_num_frames(source_num_frames, fa, fb),
        fa,
        fb,
    })
}

pub(crate) fn resolve_flow_fps_output_timing(
    source_fps: VsFramerate,
    source_num_frames: usize,
    requested_num: i64,
    requested_den: i64,
    filter_name: &str,
) -> Result<OutputTiming> {
    let (target_num, target_den) = resolve_target_fps(
        Framerate {
            numerator: source_fps.numerator,
            denominator: source_fps.denominator,
        },
        requested_num,
        requested_den,
    )?;
    let fa = target_den
        .checked_mul(source_fps.numerator)
        .ok_or_else(|| anyhow!("{filter_name}: fps ratio overflow."))?;
    let fb = target_num
        .checked_mul(source_fps.denominator)
        .ok_or_else(|| anyhow!("{filter_name}: fps ratio overflow."))?;
    let (fa, fb) = reduce_fraction(fa, fb);
    let num_frames = usize::try_from(
        (source_num_frames as u128)
            .checked_mul(u128::from(fb))
            .ok_or_else(|| anyhow!("{filter_name}: output frame count overflow."))?
            / u128::from(fa),
    )
    .map_err(|_| anyhow!("{filter_name}: output frame count overflow."))?;

    Ok(OutputTiming {
        framerate: VsFramerate {
            numerator: target_num,
            denominator: target_den,
        },
        num_frames,
        fa,
        fb,
    })
}

pub(crate) fn output_duration(
    framerate: Property<VsFramerate>,
    filter_name: &str,
) -> Result<(i64, i64)> {
    let framerate = match framerate {
        Property::Constant(framerate) => framerate,
        Property::Variable => bail!("{filter_name}: output framerate must be constant"),
    };

    let duration_num = i64::try_from(framerate.denominator)
        .map_err(|_| anyhow!("{filter_name}: output duration numerator overflow."))?;
    let duration_den = i64::try_from(framerate.numerator)
        .map_err(|_| anyhow!("{filter_name}: output duration denominator overflow."))?;

    Ok((duration_num, duration_den))
}

pub(crate) fn set_duration_props<'core>(
    frame: &mut FrameRefMut<'core>,
    framerate: Property<VsFramerate>,
    filter_name: &str,
) -> Result<()> {
    let (duration_num, duration_den) = output_duration(framerate, filter_name)?;
    let mut props = frame.props_mut();
    props.set_int("_DurationNum", duration_num)?;
    props.set_int("_DurationDen", duration_den)?;
    Ok(())
}

pub(crate) fn copy_with_duration_props<'core>(
    core: CoreRef<'core>,
    src: &FrameRef<'core>,
    framerate: Property<VsFramerate>,
    filter_name: &str,
) -> Result<FrameRef<'core>> {
    let mut frame = FrameRefMut::copy_of(core, src);
    set_duration_props(&mut frame, framerate, filter_name)?;
    Ok(frame.into())
}

pub(crate) fn blended_fallback<'core, T: Pixel>(
    core: CoreRef<'core>,
    src: &FrameRef<'core>,
    reference: &FrameRef<'core>,
    info: VideoInfo<'core>,
    filter_name: &str,
    time256: i32,
) -> Result<FrameRef<'core>> {
    let resolution = match info.resolution {
        Property::Constant(resolution) => resolution,
        Property::Variable => bail!("{filter_name}: variable resolution not supported"),
    };

    // SAFETY: all written planes are fully initialized before returning `dst`.
    let mut dst =
        unsafe { FrameRefMut::new_uninitialized(core, Some(src), info.format, resolution) };

    for plane in 0..info.format.plane_count() {
        let width = dst.width(plane);
        let height = dst.height(plane);
        let dst_stride = dst.stride(plane) / size_of::<T>();
        let src_stride = src.stride(plane) / size_of::<T>();
        let ref_stride = reference.stride(plane) / size_of::<T>();
        let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
        let src_plane = plane_with_padding::<T>(src, plane)?;
        let ref_plane = plane_with_padding::<T>(reference, plane)?;

        blend_plane(
            dst_plane, src_plane, ref_plane, dst_stride, src_stride, ref_stride, width, height,
            time256,
        );
    }

    set_duration_props(&mut dst, info.framerate, filter_name)?;
    Ok(dst.into())
}
