mod plane;

use anyhow::Result;
use std::mem::size_of;
use vapoursynth::{frame::Frame, prelude::Component};
use zoomvtools::frame::{FramePlanes, FramePlanesMut, PlaneRef};

pub use plane::*;
pub use zoomvtools::frame::PlaneSizeTuple;
#[allow(unused_imports)]
pub use zoomvtools::util::{
    BlockFunctions, FrameWindow, assume_init_vec, blend_plane, check_and_pad_mask_small,
    frame_window, make_sad_mask_time, make_vector_occlusion_mask_time, median, output_num_frames,
    reduce_fraction, resolve_target_fps, round_ties_to_even, select_block_functions, uninit_vec,
    vs_bitblt,
};
#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
#[allow(unused_imports)]
pub use zoomvtools::util::{has_avx2, has_avx512_skylake, has_avx512_znver5};

/// Root-crate pixel bound for VapourSynth adapters.
pub trait Pixel: zoomvtools::util::Pixel + Component {}

impl<T> Pixel for T where T: zoomvtools::util::Pixel + Component {}

pub fn frame_planes<'a, T: Component>(
    frame: &'a Frame,
    plane_count: usize,
) -> Result<FramePlanes<'a, T>> {
    let mut planes = [None, None, None];
    for (plane, slot) in planes.iter_mut().enumerate().take(plane_count) {
        *slot = Some(PlaneRef::new(plane_with_padding::<T>(frame, plane)?));
    }
    Ok(FramePlanes::new(planes))
}

pub fn frame_planes_mut<'a, T: Component>(
    frame: &'a mut Frame,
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
