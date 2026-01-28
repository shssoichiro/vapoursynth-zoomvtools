#[cfg(target_arch = "x86_64")]
mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::{mem::size_of, num::NonZeroUsize};

use cfg_if::cfg_if;

use crate::util::Pixel;

#[must_use]
#[cfg(feature = "bench")]
pub fn get_sad<T: Pixel>(
    width: NonZeroUsize,
    height: NonZeroUsize,
    src: &[T],
    src_pitch: NonZeroUsize,
    ref_: &[T],
    ref_pitch: NonZeroUsize,
) -> u64 {
    cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                // SAFETY: We check for AVX2 first
                unsafe {
                    return avx2::get_sad(width, height, src, src_pitch, ref_, ref_pitch);
                }
            }
        }
    }

    rust::get_sad(width, height, src, src_pitch, ref_, ref_pitch)
}

/// Block-size-specific SAD with dimensions baked in via const generics.
///
/// This function is designed for use with pre-selected function pointers,
/// allowing the block size dispatch to happen once at initialization rather
/// than on every call.
#[must_use]
pub fn get_sad_sized<T: Pixel, const WIDTH: usize, const HEIGHT: usize>(
    src: &[T],
    src_pitch: NonZeroUsize,
    ref_: &[T],
    ref_pitch: NonZeroUsize,
) -> u64 {
    cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                // SAFETY: We check for AVX2 first, and dispatch based on pixel size
                unsafe {
                    return match size_of::<T>() {
                        1 => avx2::get_sad_u8::<WIDTH, HEIGHT>(
                            src.as_ptr().cast(),
                            src_pitch,
                            ref_.as_ptr().cast(),
                            ref_pitch,
                        ),
                        2 => avx2::get_sad_u16::<WIDTH, HEIGHT>(
                            src.as_ptr().cast(),
                            src_pitch,
                            ref_.as_ptr().cast(),
                            ref_pitch,
                        ),
                        _ => unreachable!(),
                    };
                }
            }
        }
    }

    rust::get_sad_impl::<T, WIDTH, HEIGHT>(src, src_pitch, ref_, ref_pitch)
}
