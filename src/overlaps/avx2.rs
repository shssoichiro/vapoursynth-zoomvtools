#![allow(clippy::undocumented_unsafe_blocks)]
#![allow(unsafe_op_in_unsafe_fn)]

use std::{arch::x86_64::*, num::NonZeroUsize};

#[target_feature(enable = "avx2")]
// NOTE: Ported from C implementation
pub(super) unsafe fn overlaps_u8<const WIDTH: usize, const HEIGHT: usize>(
    dest: *mut u8,
    dest_stride_bytes: NonZeroUsize,
    src: *const u8,
    src_stride_bytes: NonZeroUsize,
    window: *const u16,
    window_stride: NonZeroUsize,
) {
    if WIDTH < 16 {
        // PERF: Benchmarked to be faster than SIMD implementation.
        return super::rust::overlaps_u8::<WIDTH, HEIGHT>(
            dest,
            dest_stride_bytes,
            src,
            src_stride_bytes,
            window,
            window_stride,
        );
    }

    let dest_stride = dest_stride_bytes.get();
    let src_stride = src_stride_bytes.get();
    let window_stride = window_stride.get();

    let zero128 = _mm_setzero_si128();

    for y in 0..HEIGHT {
        let src_row = src.add(y * src_stride);
        let dest_row = dest.add(y * dest_stride).cast::<u16>();
        let window_row = window.add(y * window_stride);
        let mut x = 0;

        while x + 16 <= WIDTH {
            let s8 = _mm_loadu_si128(src_row.add(x).cast::<__m128i>());
            let s16 = _mm256_cvtepu8_epi16(s8);
            let w16 = _mm256_loadu_si256(window_row.add(x).cast::<__m256i>());
            let d16 = _mm256_loadu_si256(dest_row.add(x).cast::<__m256i>());

            let lo = _mm256_srli_epi16(_mm256_mullo_epi16(s16, w16), 6);
            let hi = _mm256_slli_epi16(_mm256_mulhi_epi16(s16, w16), 10);
            let dest = _mm256_adds_epu16(d16, _mm256_or_si256(lo, hi));

            _mm256_storeu_si256(dest_row.add(x).cast::<__m256i>(), dest);
            x += 16;
        }

        if x + 8 <= WIDTH {
            let src = _mm_loadl_epi64(src_row.add(x).cast::<__m128i>());
            let win = _mm_loadu_si128(window_row.add(x).cast::<__m128i>());
            let dest = _mm_loadu_si128(dest_row.add(x).cast::<__m128i>());

            let src = _mm_unpacklo_epi8(src, zero128);

            let lo = _mm_mullo_epi16(src, win);
            let hi = _mm_mulhi_epi16(src, win);
            let lo = _mm_srli_epi16(lo, 6);
            let hi = _mm_slli_epi16(hi, 10);

            let dest = _mm_adds_epu16(dest, _mm_or_si128(lo, hi));
            _mm_storeu_si128(dest_row.add(x).cast::<__m128i>(), dest);

            x += 8;
        }

        while x < WIDTH {
            *dest_row.add(x) += ((*src_row.add(x) as u32 * *window_row.add(x) as u32) >> 6) as u16;
            x += 1;
        }
    }
}

#[target_feature(enable = "avx2")]
// NOTE: Custom implementation. No C implementation exists.
pub(super) unsafe fn overlaps_u16<const WIDTH: usize, const HEIGHT: usize>(
    dest: *mut u8,
    dest_stride_bytes: NonZeroUsize,
    src: *const u8,
    src_stride_bytes: NonZeroUsize,
    window: *const u16,
    window_stride: NonZeroUsize,
) {
    if WIDTH < 16 {
        // PERF: Benchmarked to be faster than SIMD implementation.
        return super::rust::overlaps_u16::<WIDTH, HEIGHT>(
            dest,
            dest_stride_bytes,
            src,
            src_stride_bytes,
            window,
            window_stride,
        );
    }

    let dest_stride = dest_stride_bytes.get();
    let src_stride = src_stride_bytes.get();
    let window_stride = window_stride.get();

    for y in 0..HEIGHT {
        let src_row = src.add(y * src_stride).cast::<u16>();
        let dest_row = dest.add(y * dest_stride).cast::<u32>();
        let window_row = window.add(y * window_stride);
        let mut x = 0;

        while x + 8 <= WIDTH {
            let s16 = _mm_loadu_si128(src_row.add(x).cast::<__m128i>());
            let w16 = _mm_loadu_si128(window_row.add(x).cast::<__m128i>());

            let s32 = _mm256_cvtepu16_epi32(s16);
            let w32 = _mm256_cvtepu16_epi32(w16);
            let prod = _mm256_srli_epi32(_mm256_mullo_epi32(s32, w32), 6);

            let d32 = _mm256_loadu_si256(dest_row.add(x).cast::<__m256i>());
            let acc = _mm256_add_epi32(d32, prod);
            _mm256_storeu_si256(dest_row.add(x).cast::<__m256i>(), acc);

            x += 8;
        }

        while x < WIDTH {
            *dest_row.add(x) += (*src_row.add(x) as u32 * *window_row.add(x) as u32) >> 6;
            x += 1;
        }
    }
}
