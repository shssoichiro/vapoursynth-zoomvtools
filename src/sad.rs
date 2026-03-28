#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use cfg_if::cfg_if;

use crate::util::Pixel;

/// Function pointer for SAD (Sum of Absolute Differences) with block size baked in.
pub type SadFn = unsafe fn(
    src: *const u8,
    src_pitch: NonZeroUsize,
    ref_: *const u8,
    ref_pitch: NonZeroUsize,
) -> u64;

/// Selects the appropriate SAD function for the given block size.
///
/// # Panics
/// Panics if the block size is not supported.
#[must_use]
pub fn select_sad<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> SadFn {
    cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                return match (size_of::<T>(), width.get(), height.get()) {
                    (1, 2, 2) => avx2::get_sad_u8::<2, 2>,
                    (1, 2, 4) => avx2::get_sad_u8::<2, 4>,
                    (1, 4, 2) => avx2::get_sad_u8::<4, 2>,
                    (1, 4, 4) => avx2::get_sad_u8::<4, 4>,
                    (1, 4, 8) => avx2::get_sad_u8::<4, 8>,
                    (1, 8, 1) => avx2::get_sad_u8::<8, 1>,
                    (1, 8, 2) => avx2::get_sad_u8::<8, 2>,
                    (1, 8, 4) => avx2::get_sad_u8::<8, 4>,
                    (1, 8, 8) => avx2::get_sad_u8::<8, 8>,
                    (1, 8, 16) => avx2::get_sad_u8::<8, 16>,
                    (1, 16, 1) => avx2::get_sad_u8::<16, 1>,
                    (1, 16, 2) => avx2::get_sad_u8::<16, 2>,
                    (1, 16, 4) => avx2::get_sad_u8::<16, 4>,
                    (1, 16, 8) => avx2::get_sad_u8::<16, 8>,
                    (1, 16, 16) => avx2::get_sad_u8::<16, 16>,
                    (1, 16, 32) => avx2::get_sad_u8::<16, 32>,
                    (1, 32, 8) => avx2::get_sad_u8::<32, 8>,
                    (1, 32, 16) => avx2::get_sad_u8::<32, 16>,
                    (1, 32, 32) => avx2::get_sad_u8::<32, 32>,
                    (1, 32, 64) => avx2::get_sad_u8::<32, 64>,
                    (1, 64, 16) => avx2::get_sad_u8::<64, 16>,
                    (1, 64, 32) => avx2::get_sad_u8::<64, 32>,
                    (1, 64, 64) => avx2::get_sad_u8::<64, 64>,
                    (1, 64, 128) => avx2::get_sad_u8::<64, 128>,
                    (1, 128, 32) => avx2::get_sad_u8::<128, 32>,
                    (1, 128, 64) => avx2::get_sad_u8::<128, 64>,
                    (1, 128, 128) => avx2::get_sad_u8::<128, 128>,
                    (2, 2, 2) => avx2::get_sad_u16::<2, 2>,
                    (2, 2, 4) => avx2::get_sad_u16::<2, 4>,
                    (2, 4, 2) => avx2::get_sad_u16::<4, 2>,
                    (2, 4, 4) => avx2::get_sad_u16::<4, 4>,
                    (2, 4, 8) => avx2::get_sad_u16::<4, 8>,
                    (2, 8, 1) => avx2::get_sad_u16::<8, 1>,
                    (2, 8, 2) => avx2::get_sad_u16::<8, 2>,
                    (2, 8, 4) => avx2::get_sad_u16::<8, 4>,
                    (2, 8, 8) => avx2::get_sad_u16::<8, 8>,
                    (2, 8, 16) => avx2::get_sad_u16::<8, 16>,
                    (2, 16, 1) => avx2::get_sad_u16::<16, 1>,
                    (2, 16, 2) => avx2::get_sad_u16::<16, 2>,
                    (2, 16, 4) => avx2::get_sad_u16::<16, 4>,
                    (2, 16, 8) => avx2::get_sad_u16::<16, 8>,
                    (2, 16, 16) => avx2::get_sad_u16::<16, 16>,
                    (2, 16, 32) => avx2::get_sad_u16::<16, 32>,
                    (2, 32, 8) => avx2::get_sad_u16::<32, 8>,
                    (2, 32, 16) => avx2::get_sad_u16::<32, 16>,
                    (2, 32, 32) => avx2::get_sad_u16::<32, 32>,
                    (2, 32, 64) => avx2::get_sad_u16::<32, 64>,
                    (2, 64, 16) => avx2::get_sad_u16::<64, 16>,
                    (2, 64, 32) => avx2::get_sad_u16::<64, 32>,
                    (2, 64, 64) => avx2::get_sad_u16::<64, 64>,
                    (2, 64, 128) => avx2::get_sad_u16::<64, 128>,
                    (2, 128, 32) => avx2::get_sad_u16::<128, 32>,
                    (2, 128, 64) => avx2::get_sad_u16::<128, 64>,
                    (2, 128, 128) => avx2::get_sad_u16::<128, 128>,
                    _ => panic!("unsupported block size for SAD: {}x{}", width, height),
                };
            }
        }
    }

    match (size_of::<T>(), width.get(), height.get()) {
        (1, 2, 2) => rust::get_sad_u8::<2, 2>,
        (1, 2, 4) => rust::get_sad_u8::<2, 4>,
        (1, 4, 2) => rust::get_sad_u8::<4, 2>,
        (1, 4, 4) => rust::get_sad_u8::<4, 4>,
        (1, 4, 8) => rust::get_sad_u8::<4, 8>,
        (1, 8, 1) => rust::get_sad_u8::<8, 1>,
        (1, 8, 2) => rust::get_sad_u8::<8, 2>,
        (1, 8, 4) => rust::get_sad_u8::<8, 4>,
        (1, 8, 8) => rust::get_sad_u8::<8, 8>,
        (1, 8, 16) => rust::get_sad_u8::<8, 16>,
        (1, 16, 1) => rust::get_sad_u8::<16, 1>,
        (1, 16, 2) => rust::get_sad_u8::<16, 2>,
        (1, 16, 4) => rust::get_sad_u8::<16, 4>,
        (1, 16, 8) => rust::get_sad_u8::<16, 8>,
        (1, 16, 16) => rust::get_sad_u8::<16, 16>,
        (1, 16, 32) => rust::get_sad_u8::<16, 32>,
        (1, 32, 8) => rust::get_sad_u8::<32, 8>,
        (1, 32, 16) => rust::get_sad_u8::<32, 16>,
        (1, 32, 32) => rust::get_sad_u8::<32, 32>,
        (1, 32, 64) => rust::get_sad_u8::<32, 64>,
        (1, 64, 16) => rust::get_sad_u8::<64, 16>,
        (1, 64, 32) => rust::get_sad_u8::<64, 32>,
        (1, 64, 64) => rust::get_sad_u8::<64, 64>,
        (1, 64, 128) => rust::get_sad_u8::<64, 128>,
        (1, 128, 32) => rust::get_sad_u8::<128, 32>,
        (1, 128, 64) => rust::get_sad_u8::<128, 64>,
        (1, 128, 128) => rust::get_sad_u8::<128, 128>,
        (2, 2, 2) => rust::get_sad_u16::<2, 2>,
        (2, 2, 4) => rust::get_sad_u16::<2, 4>,
        (2, 4, 2) => rust::get_sad_u16::<4, 2>,
        (2, 4, 4) => rust::get_sad_u16::<4, 4>,
        (2, 4, 8) => rust::get_sad_u16::<4, 8>,
        (2, 8, 1) => rust::get_sad_u16::<8, 1>,
        (2, 8, 2) => rust::get_sad_u16::<8, 2>,
        (2, 8, 4) => rust::get_sad_u16::<8, 4>,
        (2, 8, 8) => rust::get_sad_u16::<8, 8>,
        (2, 8, 16) => rust::get_sad_u16::<8, 16>,
        (2, 16, 1) => rust::get_sad_u16::<16, 1>,
        (2, 16, 2) => rust::get_sad_u16::<16, 2>,
        (2, 16, 4) => rust::get_sad_u16::<16, 4>,
        (2, 16, 8) => rust::get_sad_u16::<16, 8>,
        (2, 16, 16) => rust::get_sad_u16::<16, 16>,
        (2, 16, 32) => rust::get_sad_u16::<16, 32>,
        (2, 32, 8) => rust::get_sad_u16::<32, 8>,
        (2, 32, 16) => rust::get_sad_u16::<32, 16>,
        (2, 32, 32) => rust::get_sad_u16::<32, 32>,
        (2, 32, 64) => rust::get_sad_u16::<32, 64>,
        (2, 64, 16) => rust::get_sad_u16::<64, 16>,
        (2, 64, 32) => rust::get_sad_u16::<64, 32>,
        (2, 64, 64) => rust::get_sad_u16::<64, 64>,
        (2, 64, 128) => rust::get_sad_u16::<64, 128>,
        (2, 128, 32) => rust::get_sad_u16::<128, 32>,
        (2, 128, 64) => rust::get_sad_u16::<128, 64>,
        (2, 128, 128) => rust::get_sad_u16::<128, 128>,
        _ => panic!("unsupported block size for SAD: {}x{}", width, height),
    }
}
