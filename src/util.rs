mod block_functions;
mod cpu;
mod math;
mod plane;
#[cfg(test)]
mod tests;

use std::{fmt::Display, num::NonZeroUsize, slice::SliceIndex};

pub use block_functions::*;
use cfg_if::cfg_if;
pub use cpu::*;
#[cfg(feature = "bench")]
pub use luma::*;
pub use math::*;
use num_traits::PrimInt;
pub use plane::*;
#[cfg(feature = "bench")]
pub use sad::*;
#[cfg(feature = "bench")]
pub use satd::*;
use vapoursynth::prelude::Component;

pub trait Pixel:
    Component + Copy + Clone + Default + Send + Sync + PrimInt + Display + 'static
{
    #[must_use]
    fn from_u16_or_max_value(value: u16) -> Self;

    #[must_use]
    fn from_u32_or_max_value(value: u32) -> Self;
}

impl<T> Pixel for T
where
    T: Component + Copy + Clone + Default + Send + Sync + PrimInt + Display + 'static,
{
    fn from_u16_or_max_value(value: u16) -> Self {
        Self::from(value).unwrap_or_else(|| {
            // If conversion fails (shouldn't happen with our inputs), fallback to max
            Self::max_value()
        })
    }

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
pub fn vs_bitblt<T: Pixel>(
    dest: &mut [T],
    dest_stride: NonZeroUsize,
    src: &[T],
    src_stride: NonZeroUsize,
    row_size: NonZeroUsize,
    height: NonZeroUsize,
) {
    let height = height.get();
    let row_size = row_size.get();
    let src_stride = src_stride.get();
    let dest_stride = dest_stride.get();

    #[cfg(debug_assertions)]
    {
        // RATIONALE: Fail with detailed bounds diagnostics before indexing panics,
        // so we can identify unit mismatches (bytes vs pixels) at call sites.
        let required_dest = (height.saturating_sub(1))
            .saturating_mul(dest_stride)
            .saturating_add(row_size);
        let required_src = (height.saturating_sub(1))
            .saturating_mul(src_stride)
            .saturating_add(row_size);

        if required_dest > dest.len() || required_src > src.len() {
            let elem_size = size_of::<T>();
            let alt_dest_required = dest_stride.is_multiple_of(elem_size).then(|| {
                (height.saturating_sub(1))
                    .saturating_mul(dest_stride / elem_size)
                    .saturating_add(row_size)
            });
            let alt_src_required = src_stride.is_multiple_of(elem_size).then(|| {
                (height.saturating_sub(1))
                    .saturating_mul(src_stride / elem_size)
                    .saturating_add(row_size)
            });

            panic!(
                "vs_bitblt bounds check failed: T={}, elem_size={}, dest_len={}, src_len={}, \
                 dest_stride={}, src_stride={}, row_size={}, height={}, required_dest={}, \
                 required_src={}, alt_required_dest={:?}, alt_required_src={:?}",
                std::any::type_name::<T>(),
                elem_size,
                dest.len(),
                src.len(),
                dest_stride,
                src_stride,
                row_size,
                height,
                required_dest,
                required_src,
                alt_dest_required,
                alt_src_required,
            );
        }
    }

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

#[allow(
    clippy::inline_always,
    reason = "intended as a thin compile-time-elided wrapper"
)]
#[inline(always)]
pub fn get_dbg<T, I: SliceIndex<[T]>>(arr: &[T], index: I) -> &<I as SliceIndex<[T]>>::Output {
    cfg_if! {
        if #[cfg(debug_assertions)] {
            arr.get(index).expect("array index out of bounds")
        } else {
            unsafe{ arr.get_unchecked(index) }
        }
    }
}

#[allow(
    clippy::inline_always,
    reason = "intended as a thin compile-time-elided wrapper"
)]
#[inline(always)]
pub fn get_dbg_mut<T, I: SliceIndex<[T]>>(
    arr: &mut [T],
    index: I,
) -> &mut <I as SliceIndex<[T]>>::Output {
    cfg_if! {
        if #[cfg(debug_assertions)] {
            arr.get_mut(index).expect("array index out of bounds")
        } else {
            unsafe{ arr.get_unchecked_mut(index) }
        }
    }
}
