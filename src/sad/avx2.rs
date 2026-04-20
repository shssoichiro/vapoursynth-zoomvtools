#![allow(clippy::undocumented_unsafe_blocks)]
#![allow(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
use std::mem::size_of;
use std::{arch::x86_64::*, num::NonZeroUsize};

#[cfg(test)]
use crate::util::Pixel;

#[cfg(test)]
#[must_use]
#[target_feature(enable = "avx2")]
pub(super) unsafe fn get_sad<T: Pixel>(
    width: NonZeroUsize,
    height: NonZeroUsize,
    src: &[T],
    src_pitch: NonZeroUsize,
    ref_: &[T],
    ref_pitch: NonZeroUsize,
) -> u64 {
    match (size_of::<T>(), width.get(), height.get()) {
        (1, 2, 2) => get_sad_u8::<2, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 2, 4) => get_sad_u8::<2, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 4, 2) => get_sad_u8::<4, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 4, 4) => get_sad_u8::<4, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 4, 8) => get_sad_u8::<4, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 8, 1) => get_sad_u8::<8, 1>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 8, 2) => get_sad_u8::<8, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 8, 4) => get_sad_u8::<8, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 8, 8) => get_sad_u8::<8, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 8, 16) => get_sad_u8::<8, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 1) => get_sad_u8::<16, 1>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 2) => get_sad_u8::<16, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 4) => get_sad_u8::<16, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 8) => get_sad_u8::<16, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 16) => get_sad_u8::<16, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 16, 32) => get_sad_u8::<16, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 32, 8) => get_sad_u8::<32, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 32, 16) => get_sad_u8::<32, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 32, 32) => get_sad_u8::<32, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 32, 64) => get_sad_u8::<32, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 64, 16) => get_sad_u8::<64, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 64, 32) => get_sad_u8::<64, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 64, 64) => get_sad_u8::<64, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 64, 128) => get_sad_u8::<64, 128>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 128, 32) => get_sad_u8::<128, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 128, 64) => get_sad_u8::<128, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (1, 128, 128) => get_sad_u8::<128, 128>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 2, 2) => get_sad_u16::<2, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 2, 4) => get_sad_u16::<2, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 4, 2) => get_sad_u16::<4, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 4, 4) => get_sad_u16::<4, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 4, 8) => get_sad_u16::<4, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 8, 1) => get_sad_u16::<8, 1>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 8, 2) => get_sad_u16::<8, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 8, 4) => get_sad_u16::<8, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 8, 8) => get_sad_u16::<8, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 8, 16) => get_sad_u16::<8, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 1) => get_sad_u16::<16, 1>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 2) => get_sad_u16::<16, 2>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 4) => get_sad_u16::<16, 4>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 8) => get_sad_u16::<16, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 16) => get_sad_u16::<16, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 16, 32) => get_sad_u16::<16, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 32, 8) => get_sad_u16::<32, 8>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 32, 16) => get_sad_u16::<32, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 32, 32) => get_sad_u16::<32, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 32, 64) => get_sad_u16::<32, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 64, 16) => get_sad_u16::<64, 16>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 64, 32) => get_sad_u16::<64, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 64, 64) => get_sad_u16::<64, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 64, 128) => get_sad_u16::<64, 128>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 128, 32) => get_sad_u16::<128, 32>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 128, 64) => get_sad_u16::<128, 64>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        (2, 128, 128) => get_sad_u16::<128, 128>(
            src.as_ptr().cast(),
            src_pitch,
            ref_.as_ptr().cast(),
            ref_pitch,
        ),
        _ => unreachable!("unsupported block size"),
    }
}

/// Block-size-specific SAD for u8 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
// NOTE: Ported from C implementation
pub(crate) unsafe fn get_sad_u8<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u8,
    src_pitch: NonZeroUsize,
    ref_: *const u8,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    let sum = if WIDTH >= 32 {
        let mut acc256 = _mm256_setzero_si256();

        for j in 0..HEIGHT {
            let src_row = src.add(j * src_pitch);
            let ref_row = ref_.add(j * ref_pitch);

            for i in (0..WIDTH).step_by(32) {
                let s = _mm256_loadu_si256(src_row.add(i) as *const __m256i);
                let r = _mm256_loadu_si256(ref_row.add(i) as *const __m256i);
                acc256 = _mm256_add_epi64(acc256, _mm256_sad_epu8(s, r));
            }
        }

        // Reduce acc256: add high and low 128-bit lanes
        let acc256_lo = _mm256_castsi256_si128(acc256);
        let acc256_hi = _mm256_extracti128_si256(acc256, 1);
        _mm_add_epi64(acc256_lo, acc256_hi)
    } else {
        let mut acc128 = _mm_setzero_si128();

        for j in 0..HEIGHT {
            let src_row = src.add(j * src_pitch);
            let ref_row = ref_.add(j * ref_pitch);

            match WIDTH {
                16 => {
                    let s = _mm_loadu_si128(src_row as *const __m128i);
                    let r = _mm_loadu_si128(ref_row as *const __m128i);
                    acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
                }
                8 => {
                    let s = _mm_loadl_epi64(src_row as *const __m128i);
                    let r = _mm_loadl_epi64(ref_row as *const __m128i);
                    acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
                }
                4 => {
                    let s_bytes = (src_row as *const u32).read_unaligned();
                    let r_bytes = (ref_row as *const u32).read_unaligned();
                    let s = _mm_cvtsi32_si128(s_bytes as i32);
                    let r = _mm_cvtsi32_si128(r_bytes as i32);
                    acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
                }
                2 => {
                    let s_bytes = (src_row as *const u16).read_unaligned();
                    let r_bytes = (ref_row as *const u16).read_unaligned();
                    let s = _mm_cvtsi32_si128(s_bytes as i32);
                    let r = _mm_cvtsi32_si128(r_bytes as i32);
                    acc128 = _mm_add_epi64(acc128, _mm_sad_epu8(s, r));
                }
                _ => unreachable!(),
            }
        }
        acc128
    };

    // Reduce 2x u64 lanes to scalar
    let high = _mm_unpackhi_epi64(sum, sum);
    let total = _mm_add_epi64(sum, high);
    _mm_cvtsi128_si64(total) as u64
}

/// Block-size-specific SAD for u16 pixels.
/// Made pub(crate) to allow direct access for pre-selected function pointers.
#[must_use]
#[target_feature(enable = "avx2")]
// NOTE: Ported from C implementation
pub(crate) unsafe fn get_sad_u16<const WIDTH: usize, const HEIGHT: usize>(
    src: *const u8,
    src_pitch: NonZeroUsize,
    ref_: *const u8,
    ref_pitch: NonZeroUsize,
) -> u64 {
    let src: *const u16 = src.cast();
    let ref_: *const u16 = ref_.cast();
    let src_pitch = src_pitch.get();
    let ref_pitch = ref_pitch.get();

    let mut sum = if WIDTH >= 16 {
        let mut acc256 = _mm256_setzero_si256();
        let zero256 = _mm256_setzero_si256();

        for j in 0..HEIGHT {
            let src_row = src.add(j * src_pitch);
            let ref_row = ref_.add(j * ref_pitch);

            for i in (0..WIDTH).step_by(16) {
                let s = _mm256_loadu_si256(src_row.add(i) as *const __m256i);
                let r = _mm256_loadu_si256(ref_row.add(i) as *const __m256i);
                let abs_diff = _mm256_sub_epi16(_mm256_max_epu16(s, r), _mm256_min_epu16(s, r));
                acc256 = _mm256_add_epi32(acc256, _mm256_unpacklo_epi16(abs_diff, zero256));
                acc256 = _mm256_add_epi32(acc256, _mm256_unpackhi_epi16(abs_diff, zero256));
            }
        }

        // Reduce acc256: add high and low 128-bit lanes
        let acc256_lo = _mm256_castsi256_si128(acc256);
        let acc256_hi = _mm256_extracti128_si256(acc256, 1);
        _mm_add_epi32(acc256_lo, acc256_hi)
    } else {
        let mut acc128 = _mm_setzero_si128();
        let zero128 = _mm_setzero_si128();

        for j in 0..HEIGHT {
            let src_row = src.add(j * src_pitch);
            let ref_row = ref_.add(j * ref_pitch);

            match WIDTH {
                8 => {
                    let s = _mm_loadu_si128(src_row as *const __m128i);
                    let r = _mm_loadu_si128(ref_row as *const __m128i);
                    let abs_diff = _mm_or_si128(_mm_subs_epu16(s, r), _mm_subs_epu16(r, s));
                    acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
                    acc128 = _mm_add_epi32(acc128, _mm_unpackhi_epi16(abs_diff, zero128));
                }
                4 => {
                    let s = _mm_loadl_epi64(src_row as *const __m128i);
                    let r = _mm_loadl_epi64(ref_row as *const __m128i);
                    let abs_diff = _mm_or_si128(_mm_subs_epu16(s, r), _mm_subs_epu16(r, s));
                    acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
                }
                2 => {
                    let s_bytes = (src_row as *const u32).read_unaligned();
                    let r_bytes = (ref_row as *const u32).read_unaligned();
                    let s = _mm_cvtsi32_si128(s_bytes as i32);
                    let r = _mm_cvtsi32_si128(r_bytes as i32);
                    let abs_diff = _mm_or_si128(_mm_subs_epu16(s, r), _mm_subs_epu16(r, s));
                    acc128 = _mm_add_epi32(acc128, _mm_unpacklo_epi16(abs_diff, zero128));
                }
                _ => unreachable!(),
            }
        }
        acc128
    };

    let mut m0 = _mm_srli_si128(sum, 8);
    sum = _mm_add_epi32(sum, m0);
    m0 = _mm_srli_epi64(sum, 32);
    sum = _mm_add_epi32(sum, m0);
    // double cast avoids a `cdqe` instruction
    _mm_cvtsi128_si32(sum) as u32 as u64
}
