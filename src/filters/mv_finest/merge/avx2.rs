use std::{arch::x86_64::*, num::NonZeroUsize};

use crate::{
    mv_plane::MVPlane,
    util::{Pixel, get_dbg},
};

#[target_feature(enable = "avx2")]
pub(super) fn merge_4_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    debug_assert_eq!(plane.subpel_window_offsets.len(), 4);
    debug_assert!(plane.stride.get() >= plane.padded_width.get());
    debug_assert!(dst_pitch.get() >= plane.padded_width.get() * 2);
    debug_assert!(dst.len() >= dst_pitch.get() * plane.padded_height.get() * 2);
    debug_assert!(
        src.len()
            >= plane
                .subpel_window_offsets
                .last()
                .copied()
                .unwrap_or_default()
                + plane.stride.get() * plane.padded_height.get()
    );

    match size_of::<T>() {
        1 => unsafe {
            // SAFETY: `merge_4_planes_to_big` is only called after AVX2 CPU support
            // is checked by the runtime dispatch in `merge.rs`.
            merge_4_planes_to_big_u8(
                dst.as_mut_ptr() as *mut u8,
                dst_pitch,
                src.as_ptr() as *const u8,
                plane,
            );
        },
        2 => unsafe {
            // SAFETY: `merge_4_planes_to_big` is only called after AVX2 CPU support
            // is checked by the runtime dispatch in `merge.rs`.
            merge_4_planes_to_big_u16(
                dst.as_mut_ptr() as *mut u16,
                dst_pitch,
                src.as_ptr() as *const u16,
                plane,
            );
        },
        _ => unreachable!(),
    }
}

#[target_feature(enable = "avx2")]
pub(super) fn merge_16_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    debug_assert_eq!(plane.subpel_window_offsets.len(), 16);
    debug_assert!(plane.stride.get() >= plane.padded_width.get());
    debug_assert!(dst_pitch.get() >= plane.padded_width.get() * 4);
    debug_assert!(dst.len() >= dst_pitch.get() * plane.padded_height.get() * 4);
    debug_assert!(
        src.len()
            >= plane
                .subpel_window_offsets
                .last()
                .copied()
                .unwrap_or_default()
                + plane.stride.get() * plane.padded_height.get()
    );

    match size_of::<T>() {
        1 => unsafe {
            // SAFETY: `merge_16_planes_to_big` is only called after AVX2 CPU support
            // is checked by the runtime dispatch in `merge.rs`.
            merge_16_planes_to_big_u8(
                dst.as_mut_ptr() as *mut u8,
                dst_pitch,
                src.as_ptr() as *const u8,
                plane,
            );
        },
        2 => unsafe {
            // SAFETY: `merge_16_planes_to_big` is only called after AVX2 CPU support
            // is checked by the runtime dispatch in `merge.rs`.
            merge_16_planes_to_big_u16(
                dst.as_mut_ptr() as *mut u16,
                dst_pitch,
                src.as_ptr() as *const u16,
                plane,
            );
        },
        _ => unreachable!(),
    }
}

#[target_feature(enable = "avx2")]
unsafe fn merge_4_planes_to_big_u8(
    dst: *mut u8,
    dst_pitch: NonZeroUsize,
    src: *const u8,
    plane: &MVPlane,
) {
    let dst_pitch = dst_pitch.get();
    let stride = plane.stride.get();
    let width = plane.padded_width.get();
    let height = plane.padded_height.get();
    let plane0 = src.add(*get_dbg(&plane.subpel_window_offsets, 0));
    let plane1 = src.add(*get_dbg(&plane.subpel_window_offsets, 1));
    let plane2 = src.add(*get_dbg(&plane.subpel_window_offsets, 2));
    let plane3 = src.add(*get_dbg(&plane.subpel_window_offsets, 3));

    const SIMD_WIDTH: usize = 32;
    const HALF_SIMD_WIDTH: usize = 16;

    for y in 0..height {
        // INVARIANT: Each destination row expands one source row from four adjacent
        // sub-pixel windows: [0..4), [4..8), [8..12), [12..16).
        let src0 = plane0.add(y * stride);
        let src1 = plane1.add(y * stride);
        let src2 = plane2.add(y * stride);
        let src3 = plane3.add(y * stride);

        let dst0 = dst.add(y * 2 * dst_pitch);
        let dst1 = dst.add((y * 2 + 1) * dst_pitch);

        let mut x = 0;

        while x + SIMD_WIDTH <= width {
            let p0 = _mm256_loadu_si256(src0.add(x) as *const __m256i);
            let p1 = _mm256_loadu_si256(src1.add(x) as *const __m256i);
            let p2 = _mm256_loadu_si256(src2.add(x) as *const __m256i);
            let p3 = _mm256_loadu_si256(src3.add(x) as *const __m256i);

            store_interleaved_u8_32(dst0.add(x * 2), p0, p1);
            store_interleaved_u8_32(dst1.add(x * 2), p2, p3);

            x += SIMD_WIDTH;
        }

        if x + HALF_SIMD_WIDTH <= width {
            let p0 = _mm_loadu_si128(src0.add(x) as *const __m128i);
            let p1 = _mm_loadu_si128(src1.add(x) as *const __m128i);
            let p2 = _mm_loadu_si128(src2.add(x) as *const __m128i);
            let p3 = _mm_loadu_si128(src3.add(x) as *const __m128i);

            store_interleaved_u8_16(dst0.add(x * 2), p0, p1);
            store_interleaved_u8_16(dst1.add(x * 2), p2, p3);

            x += HALF_SIMD_WIDTH;
        }

        while x < width {
            *dst0.add(x * 2) = *src0.add(x);
            *dst0.add(x * 2 + 1) = *src1.add(x);
            *dst1.add(x * 2) = *src2.add(x);
            *dst1.add(x * 2 + 1) = *src3.add(x);
            x += 1;
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn merge_4_planes_to_big_u16(
    dst: *mut u16,
    dst_pitch: NonZeroUsize,
    src: *const u16,
    plane: &MVPlane,
) {
    let dst_pitch = dst_pitch.get();
    let stride = plane.stride.get();
    let width = plane.padded_width.get();
    let height = plane.padded_height.get();
    let plane0 = src.add(*get_dbg(&plane.subpel_window_offsets, 0));
    let plane1 = src.add(*get_dbg(&plane.subpel_window_offsets, 1));
    let plane2 = src.add(*get_dbg(&plane.subpel_window_offsets, 2));
    let plane3 = src.add(*get_dbg(&plane.subpel_window_offsets, 3));

    const SIMD_WIDTH: usize = 16;
    const HALF_SIMD_WIDTH: usize = 8;

    for y in 0..height {
        // INVARIANT: Each destination row expands one source row from four adjacent
        // sub-pixel windows: [0..4), [4..8), [8..12), [12..16).
        let src0 = plane0.add(y * stride);
        let src1 = plane1.add(y * stride);
        let src2 = plane2.add(y * stride);
        let src3 = plane3.add(y * stride);

        let dst0 = dst.add(y * 2 * dst_pitch);
        let dst1 = dst.add((y * 2 + 1) * dst_pitch);

        let mut x = 0;

        while x + SIMD_WIDTH <= width {
            let p0 = _mm256_loadu_si256(src0.add(x) as *const __m256i);
            let p1 = _mm256_loadu_si256(src1.add(x) as *const __m256i);
            let p2 = _mm256_loadu_si256(src2.add(x) as *const __m256i);
            let p3 = _mm256_loadu_si256(src3.add(x) as *const __m256i);

            store_interleaved_u16_16(dst0.add(x * 2), p0, p1);
            store_interleaved_u16_16(dst1.add(x * 2), p2, p3);

            x += SIMD_WIDTH;
        }

        if x + HALF_SIMD_WIDTH <= width {
            let p0 = _mm_loadu_si128(src0.add(x) as *const __m128i);
            let p1 = _mm_loadu_si128(src1.add(x) as *const __m128i);
            let p2 = _mm_loadu_si128(src2.add(x) as *const __m128i);
            let p3 = _mm_loadu_si128(src3.add(x) as *const __m128i);

            store_interleaved_u16_8(dst0.add(x * 2), p0, p1);
            store_interleaved_u16_8(dst1.add(x * 2), p2, p3);

            x += HALF_SIMD_WIDTH;
        }

        while x < width {
            *dst0.add(x * 2) = *src0.add(x);
            *dst0.add(x * 2 + 1) = *src1.add(x);
            *dst1.add(x * 2) = *src2.add(x);
            *dst1.add(x * 2 + 1) = *src3.add(x);
            x += 1;
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn merge_16_planes_to_big_u8(
    dst: *mut u8,
    dst_pitch: NonZeroUsize,
    src: *const u8,
    plane: &MVPlane,
) {
    let dst_pitch = dst_pitch.get();
    let stride = plane.stride.get();
    let width = plane.padded_width.get();
    let height = plane.padded_height.get();
    let plane0 = src.add(*get_dbg(&plane.subpel_window_offsets, 0));
    let plane1 = src.add(*get_dbg(&plane.subpel_window_offsets, 1));
    let plane2 = src.add(*get_dbg(&plane.subpel_window_offsets, 2));
    let plane3 = src.add(*get_dbg(&plane.subpel_window_offsets, 3));
    let plane4 = src.add(*get_dbg(&plane.subpel_window_offsets, 4));
    let plane5 = src.add(*get_dbg(&plane.subpel_window_offsets, 5));
    let plane6 = src.add(*get_dbg(&plane.subpel_window_offsets, 6));
    let plane7 = src.add(*get_dbg(&plane.subpel_window_offsets, 7));
    let plane8 = src.add(*get_dbg(&plane.subpel_window_offsets, 8));
    let plane9 = src.add(*get_dbg(&plane.subpel_window_offsets, 9));
    let plane10 = src.add(*get_dbg(&plane.subpel_window_offsets, 10));
    let plane11 = src.add(*get_dbg(&plane.subpel_window_offsets, 11));
    let plane12 = src.add(*get_dbg(&plane.subpel_window_offsets, 12));
    let plane13 = src.add(*get_dbg(&plane.subpel_window_offsets, 13));
    let plane14 = src.add(*get_dbg(&plane.subpel_window_offsets, 14));
    let plane15 = src.add(*get_dbg(&plane.subpel_window_offsets, 15));

    const SIMD_WIDTH: usize = 32;
    const HALF_SIMD_WIDTH: usize = 16;

    for y in 0..height {
        let src0 = plane0.add(y * stride);
        let src1 = plane1.add(y * stride);
        let src2 = plane2.add(y * stride);
        let src3 = plane3.add(y * stride);
        let src4 = plane4.add(y * stride);
        let src5 = plane5.add(y * stride);
        let src6 = plane6.add(y * stride);
        let src7 = plane7.add(y * stride);
        let src8 = plane8.add(y * stride);
        let src9 = plane9.add(y * stride);
        let src10 = plane10.add(y * stride);
        let src11 = plane11.add(y * stride);
        let src12 = plane12.add(y * stride);
        let src13 = plane13.add(y * stride);
        let src14 = plane14.add(y * stride);
        let src15 = plane15.add(y * stride);

        let dst0 = dst.add(y * 4 * dst_pitch);
        let dst1 = dst.add((y * 4 + 1) * dst_pitch);
        let dst2 = dst.add((y * 4 + 2) * dst_pitch);
        let dst3 = dst.add((y * 4 + 3) * dst_pitch);

        let mut x = 0;

        while x + SIMD_WIDTH <= width {
            let p0 = _mm256_loadu_si256(src0.add(x) as *const __m256i);
            let p1 = _mm256_loadu_si256(src1.add(x) as *const __m256i);
            let p2 = _mm256_loadu_si256(src2.add(x) as *const __m256i);
            let p3 = _mm256_loadu_si256(src3.add(x) as *const __m256i);
            let p4 = _mm256_loadu_si256(src4.add(x) as *const __m256i);
            let p5 = _mm256_loadu_si256(src5.add(x) as *const __m256i);
            let p6 = _mm256_loadu_si256(src6.add(x) as *const __m256i);
            let p7 = _mm256_loadu_si256(src7.add(x) as *const __m256i);
            let p8 = _mm256_loadu_si256(src8.add(x) as *const __m256i);
            let p9 = _mm256_loadu_si256(src9.add(x) as *const __m256i);
            let p10 = _mm256_loadu_si256(src10.add(x) as *const __m256i);
            let p11 = _mm256_loadu_si256(src11.add(x) as *const __m256i);
            let p12 = _mm256_loadu_si256(src12.add(x) as *const __m256i);
            let p13 = _mm256_loadu_si256(src13.add(x) as *const __m256i);
            let p14 = _mm256_loadu_si256(src14.add(x) as *const __m256i);
            let p15 = _mm256_loadu_si256(src15.add(x) as *const __m256i);

            store_interleaved_4_u8_32(dst0.add(x * 4), p0, p1, p2, p3);
            store_interleaved_4_u8_32(dst1.add(x * 4), p4, p5, p6, p7);
            store_interleaved_4_u8_32(dst2.add(x * 4), p8, p9, p10, p11);
            store_interleaved_4_u8_32(dst3.add(x * 4), p12, p13, p14, p15);

            x += SIMD_WIDTH;
        }

        if x + HALF_SIMD_WIDTH <= width {
            let p0 = _mm_loadu_si128(src0.add(x) as *const __m128i);
            let p1 = _mm_loadu_si128(src1.add(x) as *const __m128i);
            let p2 = _mm_loadu_si128(src2.add(x) as *const __m128i);
            let p3 = _mm_loadu_si128(src3.add(x) as *const __m128i);
            let p4 = _mm_loadu_si128(src4.add(x) as *const __m128i);
            let p5 = _mm_loadu_si128(src5.add(x) as *const __m128i);
            let p6 = _mm_loadu_si128(src6.add(x) as *const __m128i);
            let p7 = _mm_loadu_si128(src7.add(x) as *const __m128i);
            let p8 = _mm_loadu_si128(src8.add(x) as *const __m128i);
            let p9 = _mm_loadu_si128(src9.add(x) as *const __m128i);
            let p10 = _mm_loadu_si128(src10.add(x) as *const __m128i);
            let p11 = _mm_loadu_si128(src11.add(x) as *const __m128i);
            let p12 = _mm_loadu_si128(src12.add(x) as *const __m128i);
            let p13 = _mm_loadu_si128(src13.add(x) as *const __m128i);
            let p14 = _mm_loadu_si128(src14.add(x) as *const __m128i);
            let p15 = _mm_loadu_si128(src15.add(x) as *const __m128i);

            store_interleaved_4_u8_16(dst0.add(x * 4), p0, p1, p2, p3);
            store_interleaved_4_u8_16(dst1.add(x * 4), p4, p5, p6, p7);
            store_interleaved_4_u8_16(dst2.add(x * 4), p8, p9, p10, p11);
            store_interleaved_4_u8_16(dst3.add(x * 4), p12, p13, p14, p15);

            x += HALF_SIMD_WIDTH;
        }

        while x < width {
            *dst0.add(x * 4) = *src0.add(x);
            *dst0.add(x * 4 + 1) = *src1.add(x);
            *dst0.add(x * 4 + 2) = *src2.add(x);
            *dst0.add(x * 4 + 3) = *src3.add(x);
            *dst1.add(x * 4) = *src4.add(x);
            *dst1.add(x * 4 + 1) = *src5.add(x);
            *dst1.add(x * 4 + 2) = *src6.add(x);
            *dst1.add(x * 4 + 3) = *src7.add(x);
            *dst2.add(x * 4) = *src8.add(x);
            *dst2.add(x * 4 + 1) = *src9.add(x);
            *dst2.add(x * 4 + 2) = *src10.add(x);
            *dst2.add(x * 4 + 3) = *src11.add(x);
            *dst3.add(x * 4) = *src12.add(x);
            *dst3.add(x * 4 + 1) = *src13.add(x);
            *dst3.add(x * 4 + 2) = *src14.add(x);
            *dst3.add(x * 4 + 3) = *src15.add(x);
            x += 1;
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn merge_16_planes_to_big_u16(
    dst: *mut u16,
    dst_pitch: NonZeroUsize,
    src: *const u16,
    plane: &MVPlane,
) {
    let dst_pitch = dst_pitch.get();
    let stride = plane.stride.get();
    let width = plane.padded_width.get();
    let height = plane.padded_height.get();
    let plane0 = src.add(*get_dbg(&plane.subpel_window_offsets, 0));
    let plane1 = src.add(*get_dbg(&plane.subpel_window_offsets, 1));
    let plane2 = src.add(*get_dbg(&plane.subpel_window_offsets, 2));
    let plane3 = src.add(*get_dbg(&plane.subpel_window_offsets, 3));
    let plane4 = src.add(*get_dbg(&plane.subpel_window_offsets, 4));
    let plane5 = src.add(*get_dbg(&plane.subpel_window_offsets, 5));
    let plane6 = src.add(*get_dbg(&plane.subpel_window_offsets, 6));
    let plane7 = src.add(*get_dbg(&plane.subpel_window_offsets, 7));
    let plane8 = src.add(*get_dbg(&plane.subpel_window_offsets, 8));
    let plane9 = src.add(*get_dbg(&plane.subpel_window_offsets, 9));
    let plane10 = src.add(*get_dbg(&plane.subpel_window_offsets, 10));
    let plane11 = src.add(*get_dbg(&plane.subpel_window_offsets, 11));
    let plane12 = src.add(*get_dbg(&plane.subpel_window_offsets, 12));
    let plane13 = src.add(*get_dbg(&plane.subpel_window_offsets, 13));
    let plane14 = src.add(*get_dbg(&plane.subpel_window_offsets, 14));
    let plane15 = src.add(*get_dbg(&plane.subpel_window_offsets, 15));

    const SIMD_WIDTH: usize = 16;
    const HALF_SIMD_WIDTH: usize = 8;

    for y in 0..height {
        let src0 = plane0.add(y * stride);
        let src1 = plane1.add(y * stride);
        let src2 = plane2.add(y * stride);
        let src3 = plane3.add(y * stride);
        let src4 = plane4.add(y * stride);
        let src5 = plane5.add(y * stride);
        let src6 = plane6.add(y * stride);
        let src7 = plane7.add(y * stride);
        let src8 = plane8.add(y * stride);
        let src9 = plane9.add(y * stride);
        let src10 = plane10.add(y * stride);
        let src11 = plane11.add(y * stride);
        let src12 = plane12.add(y * stride);
        let src13 = plane13.add(y * stride);
        let src14 = plane14.add(y * stride);
        let src15 = plane15.add(y * stride);

        let dst0 = dst.add(y * 4 * dst_pitch);
        let dst1 = dst.add((y * 4 + 1) * dst_pitch);
        let dst2 = dst.add((y * 4 + 2) * dst_pitch);
        let dst3 = dst.add((y * 4 + 3) * dst_pitch);

        let mut x = 0;

        while x + SIMD_WIDTH <= width {
            let p0 = _mm256_loadu_si256(src0.add(x) as *const __m256i);
            let p1 = _mm256_loadu_si256(src1.add(x) as *const __m256i);
            let p2 = _mm256_loadu_si256(src2.add(x) as *const __m256i);
            let p3 = _mm256_loadu_si256(src3.add(x) as *const __m256i);
            let p4 = _mm256_loadu_si256(src4.add(x) as *const __m256i);
            let p5 = _mm256_loadu_si256(src5.add(x) as *const __m256i);
            let p6 = _mm256_loadu_si256(src6.add(x) as *const __m256i);
            let p7 = _mm256_loadu_si256(src7.add(x) as *const __m256i);
            let p8 = _mm256_loadu_si256(src8.add(x) as *const __m256i);
            let p9 = _mm256_loadu_si256(src9.add(x) as *const __m256i);
            let p10 = _mm256_loadu_si256(src10.add(x) as *const __m256i);
            let p11 = _mm256_loadu_si256(src11.add(x) as *const __m256i);
            let p12 = _mm256_loadu_si256(src12.add(x) as *const __m256i);
            let p13 = _mm256_loadu_si256(src13.add(x) as *const __m256i);
            let p14 = _mm256_loadu_si256(src14.add(x) as *const __m256i);
            let p15 = _mm256_loadu_si256(src15.add(x) as *const __m256i);

            store_interleaved_4_u16_16(dst0.add(x * 4), p0, p1, p2, p3);
            store_interleaved_4_u16_16(dst1.add(x * 4), p4, p5, p6, p7);
            store_interleaved_4_u16_16(dst2.add(x * 4), p8, p9, p10, p11);
            store_interleaved_4_u16_16(dst3.add(x * 4), p12, p13, p14, p15);

            x += SIMD_WIDTH;
        }

        if x + HALF_SIMD_WIDTH <= width {
            let p0 = _mm_loadu_si128(src0.add(x) as *const __m128i);
            let p1 = _mm_loadu_si128(src1.add(x) as *const __m128i);
            let p2 = _mm_loadu_si128(src2.add(x) as *const __m128i);
            let p3 = _mm_loadu_si128(src3.add(x) as *const __m128i);
            let p4 = _mm_loadu_si128(src4.add(x) as *const __m128i);
            let p5 = _mm_loadu_si128(src5.add(x) as *const __m128i);
            let p6 = _mm_loadu_si128(src6.add(x) as *const __m128i);
            let p7 = _mm_loadu_si128(src7.add(x) as *const __m128i);
            let p8 = _mm_loadu_si128(src8.add(x) as *const __m128i);
            let p9 = _mm_loadu_si128(src9.add(x) as *const __m128i);
            let p10 = _mm_loadu_si128(src10.add(x) as *const __m128i);
            let p11 = _mm_loadu_si128(src11.add(x) as *const __m128i);
            let p12 = _mm_loadu_si128(src12.add(x) as *const __m128i);
            let p13 = _mm_loadu_si128(src13.add(x) as *const __m128i);
            let p14 = _mm_loadu_si128(src14.add(x) as *const __m128i);
            let p15 = _mm_loadu_si128(src15.add(x) as *const __m128i);

            store_interleaved_4_u16_8(dst0.add(x * 4), p0, p1, p2, p3);
            store_interleaved_4_u16_8(dst1.add(x * 4), p4, p5, p6, p7);
            store_interleaved_4_u16_8(dst2.add(x * 4), p8, p9, p10, p11);
            store_interleaved_4_u16_8(dst3.add(x * 4), p12, p13, p14, p15);

            x += HALF_SIMD_WIDTH;
        }

        while x < width {
            *dst0.add(x * 4) = *src0.add(x);
            *dst0.add(x * 4 + 1) = *src1.add(x);
            *dst0.add(x * 4 + 2) = *src2.add(x);
            *dst0.add(x * 4 + 3) = *src3.add(x);
            *dst1.add(x * 4) = *src4.add(x);
            *dst1.add(x * 4 + 1) = *src5.add(x);
            *dst1.add(x * 4 + 2) = *src6.add(x);
            *dst1.add(x * 4 + 3) = *src7.add(x);
            *dst2.add(x * 4) = *src8.add(x);
            *dst2.add(x * 4 + 1) = *src9.add(x);
            *dst2.add(x * 4 + 2) = *src10.add(x);
            *dst2.add(x * 4 + 3) = *src11.add(x);
            *dst3.add(x * 4) = *src12.add(x);
            *dst3.add(x * 4 + 1) = *src13.add(x);
            *dst3.add(x * 4 + 2) = *src14.add(x);
            *dst3.add(x * 4 + 3) = *src15.add(x);
            x += 1;
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_u8_32(dst: *mut u8, a: __m256i, b: __m256i) {
    let lo = _mm256_unpacklo_epi8(a, b);
    let hi = _mm256_unpackhi_epi8(a, b);
    let first = _mm256_permute2x128_si256(lo, hi, 0x20);
    let second = _mm256_permute2x128_si256(lo, hi, 0x31);
    _mm256_storeu_si256(dst as *mut __m256i, first);
    _mm256_storeu_si256(dst.add(32) as *mut __m256i, second);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_u8_16(dst: *mut u8, a: __m128i, b: __m128i) {
    let lo = _mm_unpacklo_epi8(a, b);
    let hi = _mm_unpackhi_epi8(a, b);
    _mm_storeu_si128(dst as *mut __m128i, lo);
    _mm_storeu_si128(dst.add(16) as *mut __m128i, hi);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_4_u8_32(dst: *mut u8, a: __m256i, b: __m256i, c: __m256i, d: __m256i) {
    let ab_lo = _mm256_unpacklo_epi8(a, b);
    let ab_hi = _mm256_unpackhi_epi8(a, b);
    let cd_lo = _mm256_unpacklo_epi8(c, d);
    let cd_hi = _mm256_unpackhi_epi8(c, d);
    let out0 = _mm256_unpacklo_epi16(ab_lo, cd_lo);
    let out1 = _mm256_unpackhi_epi16(ab_lo, cd_lo);
    let out2 = _mm256_unpacklo_epi16(ab_hi, cd_hi);
    let out3 = _mm256_unpackhi_epi16(ab_hi, cd_hi);
    let first = _mm256_permute2x128_si256(out0, out1, 0x20);
    let second = _mm256_permute2x128_si256(out2, out3, 0x20);
    let third = _mm256_permute2x128_si256(out0, out1, 0x31);
    let fourth = _mm256_permute2x128_si256(out2, out3, 0x31);
    _mm256_storeu_si256(dst as *mut __m256i, first);
    _mm256_storeu_si256(dst.add(32) as *mut __m256i, second);
    _mm256_storeu_si256(dst.add(64) as *mut __m256i, third);
    _mm256_storeu_si256(dst.add(96) as *mut __m256i, fourth);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_4_u8_16(dst: *mut u8, a: __m128i, b: __m128i, c: __m128i, d: __m128i) {
    let ab_lo = _mm_unpacklo_epi8(a, b);
    let ab_hi = _mm_unpackhi_epi8(a, b);
    let cd_lo = _mm_unpacklo_epi8(c, d);
    let cd_hi = _mm_unpackhi_epi8(c, d);
    let out0 = _mm_unpacklo_epi16(ab_lo, cd_lo);
    let out1 = _mm_unpackhi_epi16(ab_lo, cd_lo);
    let out2 = _mm_unpacklo_epi16(ab_hi, cd_hi);
    let out3 = _mm_unpackhi_epi16(ab_hi, cd_hi);
    _mm_storeu_si128(dst as *mut __m128i, out0);
    _mm_storeu_si128(dst.add(16) as *mut __m128i, out1);
    _mm_storeu_si128(dst.add(32) as *mut __m128i, out2);
    _mm_storeu_si128(dst.add(48) as *mut __m128i, out3);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_u16_16(dst: *mut u16, a: __m256i, b: __m256i) {
    let lo = _mm256_unpacklo_epi16(a, b);
    let hi = _mm256_unpackhi_epi16(a, b);
    let first = _mm256_permute2x128_si256(lo, hi, 0x20);
    let second = _mm256_permute2x128_si256(lo, hi, 0x31);
    _mm256_storeu_si256(dst as *mut __m256i, first);
    _mm256_storeu_si256(dst.add(16) as *mut __m256i, second);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_u16_8(dst: *mut u16, a: __m128i, b: __m128i) {
    let lo = _mm_unpacklo_epi16(a, b);
    let hi = _mm_unpackhi_epi16(a, b);
    _mm_storeu_si128(dst as *mut __m128i, lo);
    _mm_storeu_si128(dst.add(8) as *mut __m128i, hi);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_4_u16_16(
    dst: *mut u16,
    a: __m256i,
    b: __m256i,
    c: __m256i,
    d: __m256i,
) {
    let ab_lo = _mm256_unpacklo_epi16(a, b);
    let ab_hi = _mm256_unpackhi_epi16(a, b);
    let cd_lo = _mm256_unpacklo_epi16(c, d);
    let cd_hi = _mm256_unpackhi_epi16(c, d);
    let out0 = _mm256_unpacklo_epi32(ab_lo, cd_lo);
    let out1 = _mm256_unpackhi_epi32(ab_lo, cd_lo);
    let out2 = _mm256_unpacklo_epi32(ab_hi, cd_hi);
    let out3 = _mm256_unpackhi_epi32(ab_hi, cd_hi);
    let first = _mm256_permute2x128_si256(out0, out1, 0x20);
    let second = _mm256_permute2x128_si256(out2, out3, 0x20);
    let third = _mm256_permute2x128_si256(out0, out1, 0x31);
    let fourth = _mm256_permute2x128_si256(out2, out3, 0x31);
    _mm256_storeu_si256(dst as *mut __m256i, first);
    _mm256_storeu_si256(dst.add(16) as *mut __m256i, second);
    _mm256_storeu_si256(dst.add(32) as *mut __m256i, third);
    _mm256_storeu_si256(dst.add(48) as *mut __m256i, fourth);
}

#[target_feature(enable = "avx2")]
unsafe fn store_interleaved_4_u16_8(dst: *mut u16, a: __m128i, b: __m128i, c: __m128i, d: __m128i) {
    let ab_lo = _mm_unpacklo_epi16(a, b);
    let ab_hi = _mm_unpackhi_epi16(a, b);
    let cd_lo = _mm_unpacklo_epi16(c, d);
    let cd_hi = _mm_unpackhi_epi16(c, d);
    let out0 = _mm_unpacklo_epi32(ab_lo, cd_lo);
    let out1 = _mm_unpackhi_epi32(ab_lo, cd_lo);
    let out2 = _mm_unpacklo_epi32(ab_hi, cd_hi);
    let out3 = _mm_unpackhi_epi32(ab_hi, cd_hi);
    _mm_storeu_si128(dst as *mut __m128i, out0);
    _mm_storeu_si128(dst.add(8) as *mut __m128i, out1);
    _mm_storeu_si128(dst.add(16) as *mut __m128i, out2);
    _mm_storeu_si128(dst.add(24) as *mut __m128i, out3);
}
