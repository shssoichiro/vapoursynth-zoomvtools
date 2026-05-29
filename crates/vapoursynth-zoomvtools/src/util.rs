mod plane;

#[cfg(test)]
mod tests;

use anyhow::Result;
use std::{mem::size_of, num::NonZeroUsize};
use vapoursynth::{frame::Frame as VsFrame, prelude::Component};
use zoomvtools::{
    Frame as CoreFrame, FramePlane, FramePlanes, FramePlanesMut, FrameView, PlaneRef,
};

pub use plane::*;
pub use zoomvtools::PlaneSizeTuple;
#[allow(unused_imports)]
pub use zoomvtools::{
    FrameWindow, blend_plane, check_and_pad_mask_small, frame_window,
    make_vector_occlusion_mask_time, reduce_fraction, resolve_target_fps,
};
/// Root-crate pixel bound for VapourSynth adapters.
pub trait Pixel: zoomvtools::Pixel + Component {}

impl<T> Pixel for T where T: zoomvtools::Pixel + Component {}

/// Returns `true` if the current machine supports the AVX2 instruction set.
#[cfg(all(target_arch = "x86_64", feature = "avx2", target_feature = "avx2"))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[inline]
pub fn has_avx2() -> bool {
    true
}

/// Returns `true` if the current machine supports the AVX2 instruction set.
#[cfg(all(target_arch = "x86_64", feature = "avx2", not(target_feature = "avx2")))]
#[must_use]
#[inline]
pub fn has_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Returns `true` if the current machine supports the AVX2 instruction set.
#[cfg(not(all(target_arch = "x86_64", feature = "avx2")))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[allow(dead_code)]
#[inline]
pub fn has_avx2() -> bool {
    false
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    all(
        target_feature = "avx512f",
        target_feature = "avx512cd",
        target_feature = "avx512vl",
        target_feature = "avx512dq",
        target_feature = "avx512bw"
    )
))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[inline]
pub fn has_avx512_skylake() -> bool {
    true
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    not(all(
        target_feature = "avx512f",
        target_feature = "avx512cd",
        target_feature = "avx512vl",
        target_feature = "avx512dq",
        target_feature = "avx512bw"
    ))
))]
#[must_use]
#[inline]
pub fn has_avx512_skylake() -> bool {
    is_x86_feature_detected!("avx512f")
        && is_x86_feature_detected!("avx512cd")
        && is_x86_feature_detected!("avx512vl")
        && is_x86_feature_detected!("avx512dq")
        && is_x86_feature_detected!("avx512bw")
}

#[cfg(not(all(target_arch = "x86_64", feature = "avx512")))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[allow(dead_code)]
#[inline]
pub fn has_avx512_skylake() -> bool {
    false
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    all(
        target_feature = "avx512vpopcntdq",
        target_feature = "avx512ifma",
        target_feature = "avx512vbmi",
        target_feature = "avx512vnni",
        target_feature = "avx512vbmi2",
        target_feature = "avx512bitalg",
        target_feature = "vpclmulqdq",
        target_feature = "gfni",
        target_feature = "vaes"
    )
))]
#[must_use]
#[inline]
fn has_avx512_znver4() -> bool {
    has_avx512_skylake()
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    not(all(
        target_feature = "avx512vpopcntdq",
        target_feature = "avx512ifma",
        target_feature = "avx512vbmi",
        target_feature = "avx512vnni",
        target_feature = "avx512vbmi2",
        target_feature = "avx512bitalg",
        target_feature = "vpclmulqdq",
        target_feature = "gfni",
        target_feature = "vaes"
    ))
))]
#[must_use]
#[inline]
fn has_avx512_znver4() -> bool {
    has_avx512_skylake()
        && is_x86_feature_detected!("avx512vpopcntdq")
        && is_x86_feature_detected!("avx512ifma")
        && is_x86_feature_detected!("avx512vbmi")
        && is_x86_feature_detected!("avx512vnni")
        && is_x86_feature_detected!("avx512vbmi2")
        && is_x86_feature_detected!("avx512bitalg")
        && is_x86_feature_detected!("vpclmulqdq")
        && is_x86_feature_detected!("gfni")
        && is_x86_feature_detected!("vaes")
}

#[cfg(not(all(target_arch = "x86_64", feature = "avx512")))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[allow(dead_code)]
#[inline]
fn has_avx512_znver4() -> bool {
    false
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    target_feature = "avx512vp2intersect"
))]
#[must_use]
#[inline]
pub fn has_avx512_znver5() -> bool {
    has_avx512_znver4()
}

#[cfg(all(
    target_arch = "x86_64",
    feature = "avx512",
    not(target_feature = "avx512vp2intersect")
))]
#[must_use]
#[inline]
pub fn has_avx512_znver5() -> bool {
    has_avx512_znver4() && is_x86_feature_detected!("avx512vp2intersect")
}

#[cfg(not(all(target_arch = "x86_64", feature = "avx512")))]
#[must_use]
#[expect(
    clippy::missing_const_for_fn,
    reason = "must be compatible with non-avx2 version"
)]
#[allow(dead_code)]
#[inline]
pub fn has_avx512_znver5() -> bool {
    false
}

#[must_use]
#[inline]
pub fn output_num_frames(input_frames: usize, fa: u64, fb: u64) -> usize {
    1 + (input_frames - 1) * usize::try_from(fb).expect("fps ratio fits usize")
        / usize::try_from(fa).expect("fps ratio fits usize")
}

pub fn frame_planes<'a, T: Component>(
    frame: &'a VsFrame,
    plane_count: usize,
) -> Result<FramePlanes<'a, T>> {
    let mut planes = [None, None, None];
    for (plane, slot) in planes.iter_mut().enumerate().take(plane_count) {
        *slot = Some(PlaneRef::new(plane_with_padding::<T>(frame, plane)?));
    }
    Ok(FramePlanes::new(planes))
}

pub fn frame_planes_mut<'a, T: Component>(
    frame: &'a mut VsFrame,
    plane_count: usize,
) -> Result<FramePlanesMut<'a, T>> {
    let mut planes: [Option<&'a mut [T]>; 3] = [None, None, None];
    for (plane, slot) in planes.iter_mut().enumerate().take(plane_count) {
        let data_ptr = frame.data_ptr_mut(plane);
        let stride = frame.stride(plane);
        let height = frame.height(plane);
        let bytes_per_pixel = size_of::<T>();
        // SAFETY: Each VapourSynth plane is a distinct allocation. We materialize one mutable
        // slice per plane and store them without aliasing across plane indices.
        *slot = Some(unsafe {
            std::slice::from_raw_parts_mut(data_ptr.cast::<T>(), stride * height / bytes_per_pixel)
        });
    }
    Ok(FramePlanesMut::new(planes))
}

pub fn frame_view_from_vs<'a, T: Component>(
    frame: &'a VsFrame,
    plane_count: usize,
) -> Result<FrameView<'a, T>> {
    Ok(FrameView::new(
        frame_planes(frame, plane_count)?,
        frame_pitch_from_vs::<T>(frame, plane_count),
    ))
}

fn frame_pitch_from_vs<T: Component>(frame: &VsFrame, plane_count: usize) -> PlaneSizeTuple {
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

pub fn owned_frame_from_vs<T: Component + Clone>(
    frame: &VsFrame,
    plane_count: usize,
) -> Result<CoreFrame<T>> {
    let mut planes = [None, None, None];
    for (plane, slot) in planes.iter_mut().enumerate().take(plane_count) {
        let stride = frame.stride(plane) / size_of::<T>();
        let height = frame.height(plane);
        let width = frame.width(plane);
        let data = plane_with_padding::<T>(frame, plane)?
            .to_vec()
            .into_boxed_slice();
        *slot = Some(FramePlane::new(
            data,
            NonZeroUsize::new(width).expect("VapourSynth plane width cannot be zero"),
            NonZeroUsize::new(height).expect("VapourSynth plane height cannot be zero"),
            NonZeroUsize::new(stride).expect("VapourSynth plane stride cannot be zero"),
        )?);
    }

    Ok(CoreFrame::new(planes))
}

pub fn copy_owned_frame_to_vs<T: Component + Copy>(
    frame: &CoreFrame<T>,
    dest: &mut VsFrame,
    plane_count: usize,
) -> Result<()> {
    for plane in 0..plane_count {
        let src = frame
            .plane(plane)
            .ok_or_else(|| anyhow::anyhow!("owned frame is missing plane {plane}"))?;
        let dst = plane_with_padding_mut::<T>(dest, plane)?;
        if dst.len() != src.data().len() {
            anyhow::bail!(
                "owned frame plane {plane} length differs from VapourSynth destination: {} != {}",
                src.data().len(),
                dst.len()
            );
        }
        dst.copy_from_slice(src.data());
    }

    Ok(())
}
