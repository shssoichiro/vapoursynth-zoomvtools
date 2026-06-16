mod plane;

#[cfg(test)]
mod tests;

use anyhow::Result;
use semisafe::slice::copy as semisafe_copy;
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
        semisafe_copy(src.data(), dst);
    }

    Ok(())
}
