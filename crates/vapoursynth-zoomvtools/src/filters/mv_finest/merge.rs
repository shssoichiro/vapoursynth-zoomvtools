#![allow(
    dead_code,
    reason = "merge helpers are bench/test-only after core migration"
)]

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use crate::{mv_plane::MVPlane, util::Pixel};

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, name = "merge::merge_4_planes_to_big")
)]
pub fn merge_4_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
    if crate::util::has_avx2() {
        // PERF: 95% faster than scalar code
        // SAFETY: We check for AVX2 support before calling AVX2 implementation.
        unsafe {
            avx2::merge_4_planes_to_big(dst, dst_pitch, src, plane);
        }
        return;
    }

    rust::merge_4_planes_to_big(dst, dst_pitch, src, plane);
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, name = "merge::merge_16_planes_to_big")
)]
pub fn merge_16_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
    if crate::util::has_avx2() {
        // PERF: 95% faster than scalar code
        // SAFETY: We check for AVX2 support before calling AVX2 implementation.
        unsafe {
            avx2::merge_16_planes_to_big(dst, dst_pitch, src, plane);
        }
        return;
    }

    rust::merge_16_planes_to_big(dst, dst_pitch, src, plane);
}
