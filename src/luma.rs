#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use cfg_if::cfg_if;

use crate::util::Pixel;

/// Function pointer for luma_sum with block size baked in.
pub type LumaSumFn = unsafe fn(src: *const u8, src_pitch: NonZeroUsize) -> u64;

/// Selects the appropriate luma_sum function for the given block size.
///
/// # Panics
/// Panics if the block size is not supported.
#[must_use]
pub fn select_luma_sum<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> LumaSumFn {
    cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                return match (size_of::<T>(), width.get(), height.get()) {
                    (1, 4, 4) => avx2::luma_sum_u8::<4, 4>,
                    (1, 8, 4) => avx2::luma_sum_u8::<8, 4>,
                    (1, 8, 8) => avx2::luma_sum_u8::<8, 8>,
                    (1, 16, 2) => avx2::luma_sum_u8::<16, 2>,
                    (1, 16, 8) => avx2::luma_sum_u8::<16, 8>,
                    (1, 16, 16) => avx2::luma_sum_u8::<16, 16>,
                    (1, 32, 16) => avx2::luma_sum_u8::<32, 16>,
                    (1, 32, 32) => avx2::luma_sum_u8::<32, 32>,
                    (1, 64, 32) => avx2::luma_sum_u8::<64, 32>,
                    (1, 64, 64) => avx2::luma_sum_u8::<64, 64>,
                    (1, 128, 64) => avx2::luma_sum_u8::<128, 64>,
                    (1, 128, 128) => avx2::luma_sum_u8::<128, 128>,
                    (2, 4, 4) => avx2::luma_sum_u16::<4, 4>,
                    (2, 8, 4) => avx2::luma_sum_u16::<8, 4>,
                    (2, 8, 8) => avx2::luma_sum_u16::<8, 8>,
                    (2, 16, 2) => avx2::luma_sum_u16::<16, 2>,
                    (2, 16, 8) => avx2::luma_sum_u16::<16, 8>,
                    (2, 16, 16) => avx2::luma_sum_u16::<16, 16>,
                    (2, 32, 16) => avx2::luma_sum_u16::<32, 16>,
                    (2, 32, 32) => avx2::luma_sum_u16::<32, 32>,
                    (2, 64, 32) => avx2::luma_sum_u16::<64, 32>,
                    (2, 64, 64) => avx2::luma_sum_u16::<64, 64>,
                    (2, 128, 64) => avx2::luma_sum_u16::<128, 64>,
                    (2, 128, 128) => avx2::luma_sum_u16::<128, 128>,
                    _ => panic!("unsupported block size for luma_sum: {}x{}", width, height),
                };
            }
        }
    }

    match (size_of::<T>(), width.get(), height.get()) {
        (1, 4, 4) => rust::luma_sum_u8::<4, 4>,
        (1, 8, 4) => rust::luma_sum_u8::<8, 4>,
        (1, 8, 8) => rust::luma_sum_u8::<8, 8>,
        (1, 16, 2) => rust::luma_sum_u8::<16, 2>,
        (1, 16, 8) => rust::luma_sum_u8::<16, 8>,
        (1, 16, 16) => rust::luma_sum_u8::<16, 16>,
        (1, 32, 16) => rust::luma_sum_u8::<32, 16>,
        (1, 32, 32) => rust::luma_sum_u8::<32, 32>,
        (1, 64, 32) => rust::luma_sum_u8::<64, 32>,
        (1, 64, 64) => rust::luma_sum_u8::<64, 64>,
        (1, 128, 64) => rust::luma_sum_u8::<128, 64>,
        (1, 128, 128) => rust::luma_sum_u8::<128, 128>,
        (2, 4, 4) => rust::luma_sum_u16::<4, 4>,
        (2, 8, 4) => rust::luma_sum_u16::<8, 4>,
        (2, 8, 8) => rust::luma_sum_u16::<8, 8>,
        (2, 16, 2) => rust::luma_sum_u16::<16, 2>,
        (2, 16, 8) => rust::luma_sum_u16::<16, 8>,
        (2, 16, 16) => rust::luma_sum_u16::<16, 16>,
        (2, 32, 16) => rust::luma_sum_u16::<32, 16>,
        (2, 32, 32) => rust::luma_sum_u16::<32, 32>,
        (2, 64, 32) => rust::luma_sum_u16::<64, 32>,
        (2, 64, 64) => rust::luma_sum_u16::<64, 64>,
        (2, 128, 64) => rust::luma_sum_u16::<128, 64>,
        (2, 128, 128) => rust::luma_sum_u16::<128, 128>,
        _ => panic!("unsupported block size for luma_sum: {}x{}", width, height),
    }
}
