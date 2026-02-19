#![allow(clippy::undocumented_unsafe_blocks)]
#![allow(unsafe_op_in_unsafe_fn)]
#![warn(clippy::indexing_slicing, reason = "hot loops, use get_dbg")]

use std::{arch::x86_64::*, num::NonZeroUsize};

#[cfg(any(test, feature = "bench"))]
use crate::util::Pixel;

#[must_use]
#[target_feature(enable = "avx2")]
#[cfg(any(test, feature = "bench"))]
pub(super) unsafe fn get_sad<T: Pixel>(
    width: NonZeroUsize,
    height: NonZeroUsize,
    src: &[T],
    src_pitch: NonZeroUsize,
    ref_: &[T],
    ref_pitch: NonZeroUsize,
) -> u64 {
    match size_of::<T>() {
        1 => match (width.get(), height.get()) {
            (2, 2) => get_sad_u8::<2, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (2, 4) => get_sad_u8::<2, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 2) => get_sad_u8::<4, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 4) => get_sad_u8::<4, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 8) => get_sad_u8::<4, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 1) => get_sad_u8::<8, 1>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 2) => get_sad_u8::<8, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 4) => get_sad_u8::<8, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 8) => get_sad_u8::<8, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 16) => get_sad_u8::<8, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 1) => get_sad_u8::<16, 1>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 2) => get_sad_u8::<16, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 4) => get_sad_u8::<16, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 8) => get_sad_u8::<16, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 16) => get_sad_u8::<16, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 32) => get_sad_u8::<16, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 8) => get_sad_u8::<32, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 16) => get_sad_u8::<32, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 32) => get_sad_u8::<32, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 64) => get_sad_u8::<32, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 16) => get_sad_u8::<64, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 32) => get_sad_u8::<64, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 64) => get_sad_u8::<64, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 128) => get_sad_u8::<64, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 32) => get_sad_u8::<128, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 64) => get_sad_u8::<128, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 128) => get_sad_u8::<128, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            _ => unimplemented!("Invalid block size for SAD"),
        },
        2 => match (width.get(), height.get()) {
            (2, 2) => get_sad_u16::<2, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (2, 4) => get_sad_u16::<2, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 2) => get_sad_u16::<4, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 4) => get_sad_u16::<4, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (4, 8) => get_sad_u16::<4, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 1) => get_sad_u16::<8, 1>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 2) => get_sad_u16::<8, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 4) => get_sad_u16::<8, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 8) => get_sad_u16::<8, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (8, 16) => get_sad_u16::<8, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 1) => get_sad_u16::<16, 1>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 2) => get_sad_u16::<16, 2>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 4) => get_sad_u16::<16, 4>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 8) => get_sad_u16::<16, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 16) => get_sad_u16::<16, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (16, 32) => get_sad_u16::<16, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 8) => get_sad_u16::<32, 8>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 16) => get_sad_u16::<32, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 32) => get_sad_u16::<32, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (32, 64) => get_sad_u16::<32, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 16) => get_sad_u16::<64, 16>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 32) => get_sad_u16::<64, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 64) => get_sad_u16::<64, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (64, 128) => get_sad_u16::<64, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 32) => get_sad_u16::<128, 32>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 64) => get_sad_u16::<128, 64>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            (128, 128) => get_sad_u16::<128, 128>(
                src.as_ptr().cast(),
                src_pitch,
                ref_.as_ptr().cast(),
                ref_pitch,
            ),
            _ => unimplemented!("Invalid block size for SAD"),
        },
        _ => unreachable!(),
    }
}

/// Block-size-specific SAD for u8 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn get_sad_u8<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u8,
    src_pitch: NonZeroUsize,
    ref_: *const u8,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    let mut acc256 = _mm256_setzero_si256();
    let mut acc128 = _mm_setzero_si128();

    for j in 0..HEIGHT {
        let src_row = src.add(j * src_pitch);
        let ref_row = ref_.add(j * ref_pitch);
        let mut i = 0;

        while i + 32 <= WIDTH {
            let s = _mm256_loadu_si256(src_row.add(i) as *const __m256i);
            let r = _mm256_loadu_si256(ref_row.add(i) as *const __m256i);
            acc256 = _mm256_add_epi64(acc256, _mm256_sad_epu8(s, r));
            i += 32;
        }

        if i + 16 <= WIDTH {
            let s = _mm_loadu_si128(src_row.add(i) as *const __m128i);
            let r = _mm_loadu_si128(ref_row.add(i) as *const __m128i);
            acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
            i += 16;
        }

        if i + 8 <= WIDTH {
            let s = _mm_loadl_epi64(src_row.add(i) as *const __m128i);
            let r = _mm_loadl_epi64(ref_row.add(i) as *const __m128i);
            acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
            i += 8;
        }

        if i + 4 <= WIDTH {
            let s_bytes = (src_row.add(i) as *const u32).read_unaligned();
            let r_bytes = (ref_row.add(i) as *const u32).read_unaligned();
            let s = _mm_cvtsi32_si128(s_bytes as i32);
            let r = _mm_cvtsi32_si128(r_bytes as i32);
            acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
            i += 4;
        }

        if i + 2 <= WIDTH {
            let s_bytes = (src_row.add(i) as *const u16).read_unaligned();
            let r_bytes = (ref_row.add(i) as *const u16).read_unaligned();
            let s = _mm_cvtsi32_si128(s_bytes as i32);
            let r = _mm_cvtsi32_si128(r_bytes as i32);
            acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
        }
    }

    // Reduce acc256: add high and low 128-bit lanes
    let acc256_lo = _mm256_castsi256_si128(acc256);
    let acc256_hi = _mm256_extracti128_si256(acc256, 1);
    let combined = _mm_add_epi64(_mm_add_epi64(acc256_lo, acc256_hi), acc128);

    // Reduce 2x u64 lanes to scalar
    let high = _mm_unpackhi_epi64(combined, combined);
    let total = _mm_add_epi64(combined, high);
    _mm_cvtsi128_si64(total) as u64
}

/// Block-size-specific SAD for u16 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn get_sad_u16<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u16,
    src_pitch: NonZeroUsize,
    ref_: *const u16,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    let mut acc256 = _mm256_setzero_si256();
    let mut acc128 = _mm_setzero_si128();
    let zero256 = _mm256_setzero_si256();
    let zero128 = _mm_setzero_si128();

    for j in 0..HEIGHT {
        let src_row = src.add(j * src_pitch);
        let ref_row = ref_.add(j * ref_pitch);
        let mut i = 0;

        while i + 16 <= WIDTH {
            let s = _mm256_loadu_si256(src_row.add(i) as *const __m256i);
            let r = _mm256_loadu_si256(ref_row.add(i) as *const __m256i);
            let abs_diff = _mm256_sub_epi16(_mm256_max_epu16(s, r), _mm256_min_epu16(s, r));
            acc256 = _mm256_add_epi32(acc256, _mm256_unpacklo_epi16(abs_diff, zero256));
            acc256 = _mm256_add_epi32(acc256, _mm256_unpackhi_epi16(abs_diff, zero256));
            i += 16;
        }

        if i + 8 <= WIDTH {
            let s = _mm_loadu_si128(src_row.add(i) as *const __m128i);
            let r = _mm_loadu_si128(ref_row.add(i) as *const __m128i);
            let abs_diff = _mm_sub_epi16(_mm_max_epu16(s, r), _mm_min_epu16(s, r));
            acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
            acc128 = _mm_add_epi32(acc128, _mm_unpackhi_epi16(abs_diff, zero128));
            i += 8;
        }

        if i + 4 <= WIDTH {
            let s = _mm_loadl_epi64(src_row.add(i) as *const __m128i);
            let r = _mm_loadl_epi64(ref_row.add(i) as *const __m128i);
            let abs_diff = _mm_sub_epi16(_mm_max_epu16(s, r), _mm_min_epu16(s, r));
            acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
            i += 4;
        }

        if i + 2 <= WIDTH {
            let s_bytes = (src_row.add(i) as *const u32).read_unaligned();
            let r_bytes = (ref_row.add(i) as *const u32).read_unaligned();
            let s = _mm_cvtsi32_si128(s_bytes as i32);
            let r = _mm_cvtsi32_si128(r_bytes as i32);
            let abs_diff = _mm_sub_epi16(_mm_max_epu16(s, r), _mm_min_epu16(s, r));
            acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
        }
    }

    // Reduce acc256: add high and low 128-bit lanes
    let acc256_lo = _mm256_castsi256_si128(acc256);
    let acc256_hi = _mm256_extracti128_si256(acc256, 1);
    let combined = _mm_add_epi32(_mm_add_epi32(acc256_lo, acc256_hi), acc128);

    // Reduce 4 u32 lanes to scalar u64
    let hi64 = _mm_unpackhi_epi64(combined, combined);
    let sum2 = _mm_add_epi32(combined, hi64);
    let v0 = _mm_cvtsi128_si32(sum2) as u32 as u64;
    let v1 = _mm_cvtsi128_si32(_mm_srli_si128(sum2, 4)) as u32 as u64;
    v0 + v1
}
