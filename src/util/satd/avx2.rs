#![allow(clippy::undocumented_unsafe_blocks)]
#![allow(unsafe_op_in_unsafe_fn)]
#![warn(clippy::indexing_slicing, reason = "hot loops, use get_dbg")]

use std::{arch::x86_64::*, num::NonZeroUsize};

#[cfg(any(test, feature = "bench"))]
use crate::util::Pixel;
use crate::util::get_dbg_mut;

#[must_use]
#[target_feature(enable = "avx2")]
#[cfg(any(test, feature = "bench"))]
pub(super) unsafe fn get_satd<T: Pixel>(
    width: NonZeroUsize,
    height: NonZeroUsize,
    src: &[T],
    src_pitch: NonZeroUsize,
    ref_: &[T],
    ref_pitch: NonZeroUsize,
) -> u64 {
    match size_of::<T>() {
        1 => match (width.get(), height.get()) {
            (4, 4) => get_satd_u8::<4, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 4) => get_satd_u8::<8, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 8) => get_satd_u8::<8, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 8) => get_satd_u8::<16, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 16) => get_satd_u8::<16, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 16) => get_satd_u8::<32, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 32) => get_satd_u8::<32, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 32) => get_satd_u8::<64, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 64) => get_satd_u8::<64, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 64) => get_satd_u8::<128, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 128) => get_satd_u8::<128, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            _ => unimplemented!("Invalid block size for SATD"),
        },
        2 => match (width.get(), height.get()) {
            (4, 4) => get_satd_u16::<4, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 4) => get_satd_u16::<8, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 8) => get_satd_u16::<8, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 8) => get_satd_u16::<16, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 16) => get_satd_u16::<16, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 16) => get_satd_u16::<32, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 32) => get_satd_u16::<32, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 32) => get_satd_u16::<64, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 64) => get_satd_u16::<64, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 64) => get_satd_u16::<128, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 128) => get_satd_u16::<128, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            _ => unimplemented!("Invalid block size for SATD"),
        },
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------------------
// u8 implementation
// ---------------------------------------------------------------------------

/// Block-size-specific SATD for u8 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn get_satd_u8<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u8,
    src_pitch: NonZeroUsize,
    ref_: *const u8,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    if WIDTH == 4 && HEIGHT == 4 {
        return satd_4x4_u8(src, src_pitch, ref_, ref_pitch);
    }

    let mut total = 0u64;
    for y in (0..HEIGHT).step_by(4) {
        let mut x = 0;
        while x + 16 <= WIDTH {
            total += satd_16x4_u8(
                src.add(y * src_pitch + x),
                src_pitch,
                ref_.add(y * ref_pitch + x),
                ref_pitch,
            );
            x += 16;
        }
        while x + 8 <= WIDTH {
            total += satd_8x4_u8(
                src.add(y * src_pitch + x),
                src_pitch,
                ref_.add(y * ref_pitch + x),
                ref_pitch,
            );
            x += 8;
        }
    }
    total
}

/// SATD of a 4x4 u8 block. Returns the normalized (>> 1) result.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn satd_4x4_u8(src: *const u8, src_pitch: usize, ref_: *const u8, ref_pitch: usize) -> u64 {
    // Load 4 bytes per row, widen to i16, compute differences.
    // Upper 4 elements of each __m128i are zero.
    let mut rows = [_mm_setzero_si128(); 4];
    for i in 0..4 {
        let s = _mm_cvtepu8_epi16(_mm_cvtsi32_si128(
            (src.add(i * src_pitch) as *const u32).read_unaligned() as i32,
        ));
        let r = _mm_cvtepu8_epi16(_mm_cvtsi32_si128(
            (ref_.add(i * ref_pitch) as *const u32).read_unaligned() as i32,
        ));
        *get_dbg_mut(&mut rows, i) = _mm_sub_epi16(s, r);
    }

    // Vertical Hadamard (4-point butterfly across rows)
    let m0 = _mm_add_epi16(rows[0], rows[1]);
    let m1 = _mm_sub_epi16(rows[0], rows[1]);
    let m2 = _mm_add_epi16(rows[2], rows[3]);
    let m3 = _mm_sub_epi16(rows[2], rows[3]);
    rows[0] = _mm_add_epi16(m0, m2);
    rows[1] = _mm_add_epi16(m1, m3);
    rows[2] = _mm_sub_epi16(m0, m2);
    rows[3] = _mm_sub_epi16(m1, m3);

    // Horizontal Hadamard (within each register)
    for row in &mut rows {
        *row = hadamard4_horizontal_128(*row);
    }

    // Sum of absolute values → u64, normalized
    let ones = _mm_set1_epi16(1);
    let mut acc = _mm_setzero_si128();
    for row in rows {
        acc = _mm_add_epi32(acc, _mm_madd_epi16(_mm_abs_epi16(row), ones));
    }

    (hsum_4x32_128(acc) >> 1) as u64
}

/// SATD of an 8x4 u8 sub-block. Returns the normalized (>> 1) result.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn satd_8x4_u8(src: *const u8, src_pitch: usize, ref_: *const u8, ref_pitch: usize) -> u64 {
    // Load 8 bytes per row, widen to 8 × i16, compute differences.
    let mut rows = [_mm_setzero_si128(); 4];
    for i in 0..4 {
        let s = _mm_cvtepu8_epi16(_mm_loadl_epi64(src.add(i * src_pitch) as *const __m128i));
        let r = _mm_cvtepu8_epi16(_mm_loadl_epi64(ref_.add(i * ref_pitch) as *const __m128i));
        *get_dbg_mut(&mut rows, i) = _mm_sub_epi16(s, r);
    }

    // Vertical Hadamard
    let m0 = _mm_add_epi16(rows[0], rows[1]);
    let m1 = _mm_sub_epi16(rows[0], rows[1]);
    let m2 = _mm_add_epi16(rows[2], rows[3]);
    let m3 = _mm_sub_epi16(rows[2], rows[3]);
    rows[0] = _mm_add_epi16(m0, m2);
    rows[1] = _mm_add_epi16(m1, m3);
    rows[2] = _mm_sub_epi16(m0, m2);
    rows[3] = _mm_sub_epi16(m1, m3);

    // Horizontal Hadamard
    for row in &mut rows {
        *row = hadamard4_horizontal_128(*row);
    }

    // Sum of absolute values → u64, normalized
    let ones = _mm_set1_epi16(1);
    let mut acc = _mm_setzero_si128();
    for row in rows {
        acc = _mm_add_epi32(acc, _mm_madd_epi16(_mm_abs_epi16(row), ones));
    }

    (hsum_4x32_128(acc) >> 1) as u64
}

/// SATD of a 16x4 u8 region (two adjacent 8x4 sub-blocks processed in parallel
/// using 256-bit AVX2 registers). Returns the sum of both sub-blocks' normalized
/// SATD values.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn satd_16x4_u8(src: *const u8, src_pitch: usize, ref_: *const u8, ref_pitch: usize) -> u64 {
    // Load 16 bytes per row, widen to 16 × i16 in __m256i.
    // _mm256_cvtepu8_epi16 places columns 0-7 in lane 0, columns 8-15 in lane 1.
    let mut rows = [_mm256_setzero_si256(); 4];
    for i in 0..4 {
        let s = _mm256_cvtepu8_epi16(_mm_loadu_si128(src.add(i * src_pitch) as *const __m128i));
        let r = _mm256_cvtepu8_epi16(_mm_loadu_si128(ref_.add(i * ref_pitch) as *const __m128i));
        *get_dbg_mut(&mut rows, i) = _mm256_sub_epi16(s, r);
    }

    // Vertical Hadamard
    let m0 = _mm256_add_epi16(rows[0], rows[1]);
    let m1 = _mm256_sub_epi16(rows[0], rows[1]);
    let m2 = _mm256_add_epi16(rows[2], rows[3]);
    let m3 = _mm256_sub_epi16(rows[2], rows[3]);
    rows[0] = _mm256_add_epi16(m0, m2);
    rows[1] = _mm256_add_epi16(m1, m3);
    rows[2] = _mm256_sub_epi16(m0, m2);
    rows[3] = _mm256_sub_epi16(m1, m3);

    // Horizontal Hadamard (operates within each 128-bit lane independently)
    for row in &mut rows {
        *row = hadamard4_horizontal_256(*row);
    }

    // Sum of absolute values per lane
    let ones = _mm256_set1_epi16(1);
    let mut acc = _mm256_setzero_si256();
    for row in rows {
        acc = _mm256_add_epi32(acc, _mm256_madd_epi16(_mm256_abs_epi16(row), ones));
    }

    // Extract lanes and normalize each sub-block independently to match the
    // Rust reference (which applies >> 1 per 8x4 sub-block).
    let lo = _mm256_castsi256_si128(acc);
    let hi = _mm256_extracti128_si256(acc, 1);
    let satd_lo = hsum_4x32_128(lo) >> 1;
    let satd_hi = hsum_4x32_128(hi) >> 1;
    (satd_lo + satd_hi) as u64
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// 4-point Hadamard transform applied horizontally within a 128-bit register.
///
/// Operates on 8 × i16 elements as two independent groups of 4:
/// elements [0..3] and [4..7] each get a 4-point Hadamard.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn hadamard4_horizontal_128(row: __m128i) -> __m128i {
    // Stage 1: butterfly on adjacent i16 pairs
    let swap_adj = _mm_set_epi8(13, 12, 15, 14, 9, 8, 11, 10, 5, 4, 7, 6, 1, 0, 3, 2);
    let swapped = _mm_shuffle_epi8(row, swap_adj);
    let s = _mm_add_epi16(row, swapped);
    let d = _mm_sub_epi16(row, swapped);
    let step1 = _mm_blend_epi16(s, d, 0xaa);

    // Stage 2: butterfly on 32-bit pairs within each 64-bit half
    let swapped2 = _mm_shuffle_epi32(step1, 0xb1);
    let s2 = _mm_add_epi16(step1, swapped2);
    let d2 = _mm_sub_epi16(step1, swapped2);
    _mm_blend_epi16(s2, d2, 0xcc)
}

/// 256-bit variant of [`hadamard4_horizontal_128`]. Each 128-bit lane is processed
/// independently (all shuffle/blend intrinsics are lane-local in AVX2).
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn hadamard4_horizontal_256(row: __m256i) -> __m256i {
    let swap_adj = _mm256_set_epi8(
        13, 12, 15, 14, 9, 8, 11, 10, 5, 4, 7, 6, 1, 0, 3, 2, 13, 12, 15, 14, 9, 8, 11, 10, 5, 4,
        7, 6, 1, 0, 3, 2,
    );
    let swapped = _mm256_shuffle_epi8(row, swap_adj);
    let s = _mm256_add_epi16(row, swapped);
    let d = _mm256_sub_epi16(row, swapped);
    let step1 = _mm256_blend_epi16(s, d, 0xaa);

    let swapped2 = _mm256_shuffle_epi32(step1, 0xb1);
    let s2 = _mm256_add_epi16(step1, swapped2);
    let d2 = _mm256_sub_epi16(step1, swapped2);
    _mm256_blend_epi16(s2, d2, 0xcc)
}

/// Horizontal sum of 4 × i32 packed in a __m128i → scalar u32.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn hsum_4x32_128(v: __m128i) -> u32 {
    let hi64 = _mm_unpackhi_epi64(v, v);
    let sum2 = _mm_add_epi32(v, hi64);
    let hi32 = _mm_srli_si128(sum2, 4);
    let sum1 = _mm_add_epi32(sum2, hi32);
    _mm_cvtsi128_si32(sum1) as u32
}

/// 4-point Hadamard transform applied horizontally on 4 × i32 in a 128-bit
/// register. Produces a sign-variant of the canonical Hadamard (absolute values
/// are identical, which is all SATD needs).
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn hadamard4_horizontal_i32_128(row: __m128i) -> __m128i {
    // Stage 1: butterfly on adjacent i32 pairs
    let swapped = _mm_shuffle_epi32(row, 0xb1);
    let s = _mm_add_epi32(row, swapped);
    let d = _mm_sub_epi32(row, swapped);
    let step1 = _mm_blend_epi32(s, d, 0xa);

    // Stage 2: butterfly on 64-bit halves
    let swapped2 = _mm_shuffle_epi32(step1, 0x4e);
    let s2 = _mm_add_epi32(step1, swapped2);
    let d2 = _mm_sub_epi32(step1, swapped2);
    _mm_blend_epi32(s2, d2, 0xc)
}

/// 256-bit variant of [`hadamard4_horizontal_i32_128`]. Each 128-bit lane is
/// processed independently (all shuffle/blend intrinsics are lane-local in AVX2).
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn hadamard4_horizontal_i32_256(row: __m256i) -> __m256i {
    let swapped = _mm256_shuffle_epi32(row, 0xb1);
    let s = _mm256_add_epi32(row, swapped);
    let d = _mm256_sub_epi32(row, swapped);
    let step1 = _mm256_blend_epi32(s, d, 0xaa);

    let swapped2 = _mm256_shuffle_epi32(step1, 0x4e);
    let s2 = _mm256_add_epi32(step1, swapped2);
    let d2 = _mm256_sub_epi32(step1, swapped2);
    _mm256_blend_epi32(s2, d2, 0xcc)
}

// ---------------------------------------------------------------------------
// u16 implementation
// ---------------------------------------------------------------------------

/// Block-size-specific SATD for u16 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn get_satd_u16<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u16,
    src_pitch: NonZeroUsize,
    ref_: *const u16,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    if WIDTH == 4 && HEIGHT == 4 {
        return satd_4x4_u16(src, src_pitch, ref_, ref_pitch);
    }

    let mut total = 0u64;
    for y in (0..HEIGHT).step_by(4) {
        let mut x = 0;
        while x + 8 <= WIDTH {
            total += satd_8x4_u16(
                src.add(y * src_pitch + x),
                src_pitch,
                ref_.add(y * ref_pitch + x),
                ref_pitch,
            );
            x += 8;
        }
    }
    total
}

/// SATD of a 4x4 u16 block. Returns the normalized (>> 1) result.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn satd_4x4_u16(
    src: *const u16,
    src_pitch: usize,
    ref_: *const u16,
    ref_pitch: usize,
) -> u64 {
    // Load 4 u16 per row, widen to i32, compute differences.
    let mut rows = [_mm_setzero_si128(); 4];
    for i in 0..4 {
        let s = _mm_cvtepu16_epi32(_mm_loadl_epi64(src.add(i * src_pitch) as *const __m128i));
        let r = _mm_cvtepu16_epi32(_mm_loadl_epi64(ref_.add(i * ref_pitch) as *const __m128i));
        *get_dbg_mut(&mut rows, i) = _mm_sub_epi32(s, r);
    }

    // Vertical Hadamard (4-point butterfly across rows)
    let m0 = _mm_add_epi32(rows[0], rows[1]);
    let m1 = _mm_sub_epi32(rows[0], rows[1]);
    let m2 = _mm_add_epi32(rows[2], rows[3]);
    let m3 = _mm_sub_epi32(rows[2], rows[3]);
    rows[0] = _mm_add_epi32(m0, m2);
    rows[1] = _mm_add_epi32(m1, m3);
    rows[2] = _mm_sub_epi32(m0, m2);
    rows[3] = _mm_sub_epi32(m1, m3);

    // Horizontal Hadamard (within each register)
    for row in &mut rows {
        *row = hadamard4_horizontal_i32_128(*row);
    }

    // Sum of absolute values → u64, normalized
    let mut acc = _mm_setzero_si128();
    for row in rows {
        acc = _mm_add_epi32(acc, _mm_abs_epi32(row));
    }

    (hsum_4x32_128(acc) >> 1) as u64
}

/// SATD of an 8x4 u16 sub-block. Returns the normalized (>> 1) result.
///
/// Each 128-bit lane of the __m256i holds 4 × i32 (columns 0-3 and 4-7).
/// Both lanes belong to the same 8x4 block, so they are summed before
/// normalization.
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn satd_8x4_u16(
    src: *const u16,
    src_pitch: usize,
    ref_: *const u16,
    ref_pitch: usize,
) -> u64 {
    // Load 8 u16 per row, widen to 8 × i32 in __m256i, compute differences.
    let mut rows = [_mm256_setzero_si256(); 4];
    for i in 0..4 {
        let s = _mm256_cvtepu16_epi32(_mm_loadu_si128(src.add(i * src_pitch) as *const __m128i));
        let r = _mm256_cvtepu16_epi32(_mm_loadu_si128(ref_.add(i * ref_pitch) as *const __m128i));
        *get_dbg_mut(&mut rows, i) = _mm256_sub_epi32(s, r);
    }

    // Vertical Hadamard
    let m0 = _mm256_add_epi32(rows[0], rows[1]);
    let m1 = _mm256_sub_epi32(rows[0], rows[1]);
    let m2 = _mm256_add_epi32(rows[2], rows[3]);
    let m3 = _mm256_sub_epi32(rows[2], rows[3]);
    rows[0] = _mm256_add_epi32(m0, m2);
    rows[1] = _mm256_add_epi32(m1, m3);
    rows[2] = _mm256_sub_epi32(m0, m2);
    rows[3] = _mm256_sub_epi32(m1, m3);

    // Horizontal Hadamard (lane-local on 4 × i32 per lane)
    for row in &mut rows {
        *row = hadamard4_horizontal_i32_256(*row);
    }

    // Sum of absolute values
    let mut acc = _mm256_setzero_si256();
    for row in rows {
        acc = _mm256_add_epi32(acc, _mm256_abs_epi32(row));
    }

    // Combine both lanes and normalize
    let lo = _mm256_castsi256_si128(acc);
    let hi = _mm256_extracti128_si256(acc, 1);
    let combined = _mm_add_epi32(lo, hi);
    (hsum_4x32_128(combined) >> 1) as u64
}
