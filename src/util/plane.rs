use core::slice;

use anyhow::Result;
use vapoursynth::frame::Frame;
use vapoursynth::prelude::Component;

/// Gets a slice to the plane's data including its padding.
/// The `plane` function in Vapoursynth fails if a plane has padding,
/// but we need access to the padding, so we use this function to do so.
/// Works for any valid pixel component (`u8`, `u16`, `f32`, ...).
pub fn plane_with_padding<'a, T: Component>(frame: &'a Frame, plane: usize) -> Result<&'a [T]> {
    let data_ptr = frame.data_ptr(plane);
    let stride = frame.stride(plane);
    let height = frame.height(plane);
    let bytes_per_pixel = size_of::<T>();

    // SAFETY: We know the layout of the plane
    Ok(unsafe { slice::from_raw_parts(data_ptr.cast::<T>(), stride * height / bytes_per_pixel) })
}

/// Gets a slice to the plane's data including its padding.
/// The `plane` function in Vapoursynth fails if a plane has padding,
/// but we need access to the padding, so we use this function to do so.
pub fn plane_with_padding_mut<'a, T: Component>(
    frame: &'a mut Frame,
    plane: usize,
) -> Result<&'a mut [T]> {
    let data_ptr = frame.data_ptr_mut(plane);
    let stride = frame.stride(plane);
    let height = frame.height(plane);
    let bytes_per_pixel = size_of::<T>();

    // SAFETY: We know the layout of the plane
    Ok(unsafe {
        slice::from_raw_parts_mut(data_ptr.cast::<T>(), stride * height / bytes_per_pixel)
    })
}

/// Gets mutable slices to two distinct planes' data including their padding.
///
/// VapourSynth allocates each plane as a separate memory region, so slices
/// from different plane indices are guaranteed non-overlapping.
///
/// # Safety
/// `plane_a` and `plane_b` must be different plane indices. Passing the same
/// index would create aliasing mutable references (undefined behavior).
pub unsafe fn planes_with_padding_mut_2<'a, T: Component>(
    frame: &'a mut Frame,
    plane_a: usize,
    plane_b: usize,
) -> Result<(&'a mut [T], &'a mut [T])> {
    assert_ne!(plane_a, plane_b, "plane indices must be distinct");

    let ptr_a = frame.data_ptr_mut(plane_a);
    let stride_a = frame.stride(plane_a);
    let height_a = frame.height(plane_a);
    let bytes_per_pixel = size_of::<T>();
    let len_a = stride_a * height_a / bytes_per_pixel;

    let ptr_b = frame.data_ptr_mut(plane_b);
    let stride_b = frame.stride(plane_b);
    let height_b = frame.height(plane_b);
    let len_b = stride_b * height_b / bytes_per_pixel;

    // SAFETY: Different planes in VapourSynth frames are separate memory allocations,
    // so the returned slices are guaranteed non-overlapping.
    unsafe {
        let slice_a = slice::from_raw_parts_mut(ptr_a.cast::<T>(), len_a);
        let slice_b = slice::from_raw_parts_mut(ptr_b.cast::<T>(), len_b);
        Ok((slice_a, slice_b))
    }
}

/// Gets both immutable and mutable slices to the same plane's data including its padding.
/// This function allows safe access to both source and destination views of the same plane
/// data without violating Rust's borrowing rules by using raw pointers internally.
///
/// This is specifically designed to eliminate the need for cloning plane data when we need
/// to read from one part and write to another part of the same plane.
///
/// # Safety
/// The caller must ensure that the returned slices do not overlap in their actual usage.
/// While both slices reference the same underlying memory, they should be used to access
/// different logical regions (e.g., source data vs destination data within the plane).
#[allow(
    dead_code,
    reason = "root plugin now uses frame-plane adapters for core calls"
)]
pub unsafe fn plane_with_padding_split<'a, T: Component>(
    frame: &'a mut Frame,
    plane: usize,
) -> Result<(&'a [T], &'a mut [T])> {
    let data_ptr = frame.data_ptr_mut(plane);
    let stride = frame.stride(plane);
    let height = frame.height(plane);
    let bytes_per_pixel = size_of::<T>();
    let total_len = stride * height / bytes_per_pixel;

    // SAFETY: We create two slices from the same memory region, but the caller
    // is responsible for ensuring they don't overlap in actual usage.
    // This is similar to how split_at_mut works, but for the same logical data.
    unsafe {
        let src_slice = slice::from_raw_parts(data_ptr as *const T, total_len);
        let dest_slice = slice::from_raw_parts_mut(data_ptr.cast::<T>(), total_len);
        Ok((src_slice, dest_slice))
    }
}
