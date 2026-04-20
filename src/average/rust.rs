use std::num::NonZeroUsize;

use crate::util::{Pixel, get_dbg, get_dbg_mut};

// PERF: Benchmarked to be faster than C SIMD implementation.
pub(super) fn average2<T: Pixel>(
    dest: &mut [T],
    src1: &[T],
    src2: &[T],
    pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
) {
    let mut offset = 0;
    for _j in 0..height.get() {
        for i in 0..width.get() {
            match size_of::<T>() {
                1 => {
                    // Smaller types for faster 8-bit path
                    let a: u16 = get_dbg(src1, offset + i).as_();
                    let b: u16 = get_dbg(src2, offset + i).as_();
                    *get_dbg_mut(dest, offset + i) = T::from_u16_or_max_value((a + b + 1) / 2);
                }
                2 => {
                    let a: u32 = get_dbg(src1, offset + i).as_();
                    let b: u32 = get_dbg(src2, offset + i).as_();
                    *get_dbg_mut(dest, offset + i) = T::from_u32_or_max_value((a + b + 1) / 2);
                }
                _ => unreachable!(),
            }
        }
        offset += pitch.get();
    }
}
