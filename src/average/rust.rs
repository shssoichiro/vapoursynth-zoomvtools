use std::num::NonZeroUsize;

use crate::util::{Pixel, get_dbg, get_dbg_mut, opt_unwrap_dbg};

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
                    // SAFETY: (255+255+1)/2 = 255, so this will always fit in the target type
                    *get_dbg_mut(dest, offset + i) = opt_unwrap_dbg(T::from((a + b + 1) / 2));
                }
                2 => {
                    let a: u32 = get_dbg(src1, offset + i).as_();
                    let b: u32 = get_dbg(src2, offset + i).as_();
                    *get_dbg_mut(dest, offset + i) = opt_unwrap_dbg(T::from((a + b + 1) / 2));
                }
                _ => unreachable!(),
            }
        }
        offset += pitch.get();
    }
}
