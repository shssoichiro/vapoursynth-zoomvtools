mod block_functions;
#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
mod cpu;
mod fps;
mod mask;
mod math;
mod plane;
#[cfg(test)]
mod tests;

use std::{
    fmt::Display,
    mem::{ManuallyDrop, MaybeUninit},
    num::NonZeroUsize,
    slice::SliceIndex,
};

pub use block_functions::*;

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
pub use cpu::*;
pub use fps::*;
pub use mask::*;
pub use math::*;
use num_traits::{AsPrimitive, PrimInt};
pub use plane::*;
use vapoursynth::prelude::Component;

/// Represents a pixel that can be `u8` or `u16`
pub trait Pixel:
    Component
    + Copy
    + Clone
    + Default
    + Send
    + Sync
    + PrimInt
    + Display
    + AsPrimitive<u16>
    + AsPrimitive<u32>
    + AsPrimitive<u64>
    + AsPrimitive<i32>
    + AsPrimitive<i64>
    + 'static
{
    #[must_use]
    #[allow(dead_code)]
    fn from_u16_or_max_value(value: u16) -> Self;

    #[must_use]
    fn from_u32_or_max_value(value: u32) -> Self;
}

impl<T> Pixel for T
where
    T: Component
        + Copy
        + Clone
        + Default
        + Send
        + Sync
        + PrimInt
        + Display
        + AsPrimitive<u16>
        + AsPrimitive<u32>
        + AsPrimitive<u64>
        + AsPrimitive<i32>
        + AsPrimitive<i64>
        + 'static,
{
    #[inline(always)]
    fn from_u16_or_max_value(value: u16) -> Self {
        Self::from(value).unwrap_or_else(|| {
            // If conversion fails (shouldn't happen with our inputs), fallback to max
            Self::max_value()
        })
    }

    #[inline(always)]
    fn from_u32_or_max_value(value: u32) -> Self {
        Self::from(value).unwrap_or_else(|| {
            // If conversion fails (shouldn't happen with our inputs), fallback to max
            Self::max_value()
        })
    }
}

/// Performs optimized bit block transfer (bitblt) between pixel buffers.
///
/// This function efficiently copies pixel data from a source buffer to a destination
/// buffer, handling different stride sizes and memory layouts. It includes an
/// optimization for the common case where both buffers have matching strides that
/// equal the row size, allowing for a single bulk copy operation.
///
/// The function is particularly useful for copying image data between buffers with
/// different padding or when extracting rectangular regions from larger images.
/// It handles the complexity of different row strides automatically.
///
/// # Parameters
/// - `dest`: Destination buffer to copy pixels into
/// - `dest_stride`: Number of pixels per row in the destination buffer (including padding)
/// - `src`: Source buffer to copy pixels from
/// - `src_stride`: Number of pixels per row in the source buffer (including padding)
/// - `row_size`: Number of pixels to copy per row (the actual image width)
/// - `height`: Number of rows to copy (the image height)
///
/// # Performance
/// - **Fast path**: When `src_stride == dest_stride == row_size`, uses single bulk copy
/// - **Standard path**: Copies row by row when strides differ, handling padding correctly
#[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
pub fn vs_bitblt<T: Pixel>(
    dest: &mut [T],
    dest_stride_pixels: NonZeroUsize,
    src: &[T],
    src_stride_pixels: NonZeroUsize,
    row_size: NonZeroUsize,
    height: NonZeroUsize,
) {
    let height = height.get();
    let row_size = row_size.get();
    let src_stride = src_stride_pixels.get();
    let dest_stride = dest_stride_pixels.get();

    if src_stride == dest_stride && src_stride == row_size {
        // Fast path: single copy when strides match row size
        get_dbg_mut(dest, ..row_size * height).copy_from_slice(get_dbg(src, ..row_size * height));
    } else {
        // Copy row by row when strides differ
        for i in 0..height {
            let src_start = i * src_stride;
            let dest_start = i * dest_stride;
            get_dbg_mut(get_dbg_mut(dest, dest_start..), ..row_size)
                .copy_from_slice(get_dbg(get_dbg(src, src_start..), ..row_size));
        }
    }
}

#[inline(always)]
#[must_use]
pub(crate) fn uninit_vec<T>(len: usize) -> Vec<MaybeUninit<T>> {
    let mut values = Vec::with_capacity(len);
    // SAFETY: `MaybeUninit<T>` may be left uninitialized until callers write every slot.
    unsafe { values.set_len(len) };
    values
}

#[inline(always)]
#[must_use]
pub(crate) unsafe fn assume_init_vec<T>(values: Vec<MaybeUninit<T>>) -> Vec<T> {
    let mut values = ManuallyDrop::new(values);
    let ptr = values.as_mut_ptr().cast::<T>();
    let len = values.len();
    let cap = values.capacity();

    // SAFETY: Caller guarantees all elements have been initialized.
    unsafe { Vec::from_raw_parts(ptr, len, cap) }
}

#[inline(always)]
pub fn get_dbg<T, I: SliceIndex<[T]>>(arr: &[T], index: I) -> &<I as SliceIndex<[T]>>::Output {
    cfg_select! {
        debug_assertions => {
            arr.get(index).expect("array index out of bounds")
        }
        _ => {
             #[expect(
                clippy::disallowed_methods,
                reason = "this is a safe wrapper for this method"
            )]
            // SAFETY: checked in debug mode
            unsafe {
                arr.get_unchecked(index)
            }
        }
    }
}

#[inline(always)]
pub fn get_dbg_mut<T, I: SliceIndex<[T]>>(
    arr: &mut [T],
    index: I,
) -> &mut <I as SliceIndex<[T]>>::Output {
    cfg_select! {
        debug_assertions => {
            arr.get_mut(index).expect("array index out of bounds")
        }
        _ => {
            #[expect(
                clippy::disallowed_methods,
                reason = "this is a safe wrapper for this method"
            )]
            // SAFETY: checked in debug mode
            unsafe {
                arr.get_unchecked_mut(index)
            }
        }
    }
}

#[inline(always)]
pub const fn split_at_mut_dbg<T>(arr: &mut [T], index: usize) -> (&mut [T], &mut [T]) {
    cfg_select! {
        debug_assertions => {
            arr.split_at_mut(index)
        }
        _ => {
            #[expect(
                clippy::disallowed_methods,
                reason = "this is a safe wrapper for this method"
            )]
            // SAFETY: checked in debug mode
            unsafe {
                arr.split_at_mut_unchecked(index)
            }
        }
    }
}

pub type PlaneSizeTuple = (NonZeroUsize, Option<NonZeroUsize>, Option<NonZeroUsize>);

#[inline(always)]
pub const fn opt_unwrap_dbg<T>(opt: Option<T>) -> T {
    cfg_select! {
        debug_assertions => {
            #[expect(clippy::unwrap_used)]
            opt.unwrap()
        }
        _ => {
            #[expect(
                clippy::disallowed_methods,
                reason = "this is a safe wrapper for this method"
            )]
            // SAFETY: checked in debug mode
            unsafe {
                opt.unwrap_unchecked()
            }
        }
    }
}

#[inline(always)]
#[cfg(any(test, feature = "experimental"))]
#[allow(
    dead_code,
    reason = "scalar-only and non-experimental builds compile out current callers"
)]
pub fn res_unwrap_dbg<T, E: std::fmt::Debug>(res: Result<T, E>) -> T {
    cfg_select! {
        debug_assertions => {
            #[expect(clippy::unwrap_used)]
            res.unwrap()
        }
        _ => {
            #[expect(
                clippy::disallowed_methods,
                reason = "this is a safe wrapper for this method"
            )]
            // SAFETY: checked in debug mode
            unsafe {
                res.unwrap_unchecked()
            }
        }
    }
}
