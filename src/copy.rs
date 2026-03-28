mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use crate::util::Pixel;

pub type CopyFn = unsafe fn(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
) -> u64;

#[must_use]
pub fn select_copy<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> CopyFn {
    todo!();
    cfg_if::cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                return match (size_of::<T>(), width.get(), height.get()) {
                    // (1, 4, 4) => avx2::copy_u8::<4, 4>,
                    // (1, 8, 4) => avx2::copy_u8::<8, 4>,
                    // (1, 8, 8) => avx2::copy_u8::<8, 8>,
                    // (1, 16, 2) => avx2::copy_u8::<16, 2>,
                    // (1, 16, 8) => avx2::copy_u8::<16, 8>,
                    // (1, 16, 16) => avx2::copy_u8::<16, 16>,
                    // (1, 32, 16) => avx2::copy_u8::<32, 16>,
                    // (1, 32, 32) => avx2::copy_u8::<32, 32>,
                    // (1, 64, 32) => avx2::copy_u8::<64, 32>,
                    // (1, 64, 64) => avx2::copy_u8::<64, 64>,
                    // (1, 128, 64) => avx2::copy_u8::<128, 64>,
                    // (1, 128, 128) => avx2::copy_u8::<128, 128>,
                    // (2, 4, 4) => avx2::copy_u16::<4, 4>,
                    // (2, 8, 4) => avx2::copy_u16::<8, 4>,
                    // (2, 8, 8) => avx2::copy_u16::<8, 8>,
                    // (2, 16, 2) => avx2::copy_u16::<16, 2>,
                    // (2, 16, 8) => avx2::copy_u16::<16, 8>,
                    // (2, 16, 16) => avx2::copy_u16::<16, 16>,
                    // (2, 32, 16) => avx2::copy_u16::<32, 16>,
                    // (2, 32, 32) => avx2::copy_u16::<32, 32>,
                    // (2, 64, 32) => avx2::copy_u16::<64, 32>,
                    // (2, 64, 64) => avx2::copy_u16::<64, 64>,
                    // (2, 128, 64) => avx2::copy_u16::<128, 64>,
                    // (2, 128, 128) => avx2::copy_u16::<128, 128>,
                    _ => panic!("unsupported block size for copy: {}x{}", width, height),
                };
            }
        }
    }

    match (size_of::<T>(), width.get(), height.get()) {
        // (1, 4, 4) => rust::copy_u8::<4, 4>,
        // (1, 8, 4) => rust::copy_u8::<8, 4>,
        // (1, 8, 8) => rust::copy_u8::<8, 8>,
        // (1, 16, 2) => rust::copy_u8::<16, 2>,
        // (1, 16, 8) => rust::copy_u8::<16, 8>,
        // (1, 16, 16) => rust::copy_u8::<16, 16>,
        // (1, 32, 16) => rust::copy_u8::<32, 16>,
        // (1, 32, 32) => rust::copy_u8::<32, 32>,
        // (1, 64, 32) => rust::copy_u8::<64, 32>,
        // (1, 64, 64) => rust::copy_u8::<64, 64>,
        // (1, 128, 64) => rust::copy_u8::<128, 64>,
        // (1, 128, 128) => rust::copy_u8::<128, 128>,
        // (2, 4, 4) => rust::copy_u16::<4, 4>,
        // (2, 8, 4) => rust::copy_u16::<8, 4>,
        // (2, 8, 8) => rust::copy_u16::<8, 8>,
        // (2, 16, 2) => rust::copy_u16::<16, 2>,
        // (2, 16, 8) => rust::copy_u16::<16, 8>,
        // (2, 16, 16) => rust::copy_u16::<16, 16>,
        // (2, 32, 16) => rust::copy_u16::<32, 16>,
        // (2, 32, 32) => rust::copy_u16::<32, 32>,
        // (2, 64, 32) => rust::copy_u16::<64, 32>,
        // (2, 64, 64) => rust::copy_u16::<64, 64>,
        // (2, 128, 64) => rust::copy_u16::<128, 64>,
        // (2, 128, 128) => rust::copy_u16::<128, 128>,
        _ => panic!("unsupported block size for copy: {}x{}", width, height),
    }
}
