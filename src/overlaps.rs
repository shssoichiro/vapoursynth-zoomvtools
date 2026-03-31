mod avx2;
mod rust;

#[cfg(test)]
mod tests;

use std::{
    f32::consts::PI,
    num::{NonZeroU8, NonZeroUsize},
};

use crate::util::{Pixel, get_dbg, get_dbg_mut};

#[derive(Debug, Clone)]
pub struct OverlapWindows {
    // window sizes
    nx: NonZeroUsize,
    ny: NonZeroUsize,
    // overlap sizes
    ox: usize,
    oy: usize,

    overlap_9_windows: Vec<i16>,

    f_win1_uvx: Vec<f32>,
    f_win1_uvx_first: Vec<f32>,
    f_win1_uvx_last: Vec<f32>,
    f_win1_uvy: Vec<f32>,
    f_win1_uvy_first: Vec<f32>,
    f_win1_uvy_last: Vec<f32>,
}

impl OverlapWindows {
    const WINDOW_SCALE: f32 = 2048.0;
    const WINDOW_VARIANTS: usize = 9;

    pub fn new(nx: NonZeroUsize, ny: NonZeroUsize, ox: usize, oy: usize) -> Self {
        let nx_value = nx.get();
        let ny_value = ny.get();
        let size = nx_value * ny_value;

        let (f_win1_uvx, f_win1_uvx_first, f_win1_uvx_last) =
            Self::build_axis_windows(nx_value, ox);
        let (f_win1_uvy, f_win1_uvy_first, f_win1_uvy_last) =
            Self::build_axis_windows(ny_value, oy);

        let mut overlap_9_windows = vec![0_i16; size * Self::WINDOW_VARIANTS];

        let (win_over_uvtl, rest) = overlap_9_windows.split_at_mut(size);
        let (win_over_uvtm, rest) = rest.split_at_mut(size);
        let (win_over_uvtr, rest) = rest.split_at_mut(size);
        let (win_over_uvml, rest) = rest.split_at_mut(size);
        let (win_over_uvmm, rest) = rest.split_at_mut(size);
        let (win_over_uvmr, rest) = rest.split_at_mut(size);
        let (win_over_uvbl, rest) = rest.split_at_mut(size);
        let (win_over_uvbm, win_over_uvbr) = rest.split_at_mut(size);

        for (j, ((&y_first, &y), &y_last)) in f_win1_uvy_first
            .iter()
            .zip(f_win1_uvy.iter())
            .zip(f_win1_uvy_last.iter())
            .enumerate()
        {
            let row_offset = j * nx_value;

            for (i, ((&x_first, &x), &x_last)) in f_win1_uvx_first
                .iter()
                .zip(f_win1_uvx.iter())
                .zip(f_win1_uvx_last.iter())
                .enumerate()
            {
                let idx = row_offset + i;
                *get_dbg_mut(win_over_uvtl, idx) = Self::quantize_window(y_first * x_first);
                *get_dbg_mut(win_over_uvtm, idx) = Self::quantize_window(y_first * x);
                *get_dbg_mut(win_over_uvtr, idx) = Self::quantize_window(y_first * x_last);
                *get_dbg_mut(win_over_uvml, idx) = Self::quantize_window(y * x_first);
                *get_dbg_mut(win_over_uvmm, idx) = Self::quantize_window(y * x);
                *get_dbg_mut(win_over_uvmr, idx) = Self::quantize_window(y * x_last);
                *get_dbg_mut(win_over_uvbl, idx) = Self::quantize_window(y_last * x_first);
                *get_dbg_mut(win_over_uvbm, idx) = Self::quantize_window(y_last * x);
                *get_dbg_mut(win_over_uvbr, idx) = Self::quantize_window(y_last * x_last);
            }
        }

        Self {
            nx,
            ny,
            ox,
            oy,
            overlap_9_windows,
            f_win1_uvx,
            f_win1_uvx_first,
            f_win1_uvx_last,
            f_win1_uvy,
            f_win1_uvy_first,
            f_win1_uvy_last,
        }
    }

    fn build_axis_windows(length: usize, overlap: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let overlap = overlap.min(length);

        let mut window = vec![1.0; length];
        let mut window_first = vec![1.0; length];
        let mut window_last = vec![1.0; length];

        if overlap == 0 {
            return (window, window_first, window_last);
        }

        let overlap_f = overlap as f32;
        let length_f = length as f32;
        let denominator = overlap_f * 2.0;

        for i in 0..overlap {
            let phase = (i as f32 - overlap_f + 0.5) / denominator;
            let value = Self::cosine_squared(phase);
            *get_dbg_mut(&mut window, i) = value;
            *get_dbg_mut(&mut window_last, i) = value;
        }

        for i in length - overlap..length {
            let phase = (i as f32 - length_f + overlap_f + 0.5) / denominator;
            let value = Self::cosine_squared(phase);
            *get_dbg_mut(&mut window, i) = value;
            *get_dbg_mut(&mut window_first, i) = value;
        }

        (window, window_first, window_last)
    }

    fn cosine_squared(value: f32) -> f32 {
        let cosine = (PI * value).cos();
        cosine * cosine
    }

    fn quantize_window(value: f32) -> i16 {
        value.mul_add(Self::WINDOW_SCALE, 0.5) as i16
    }

    const fn size(&self) -> usize {
        self.nx.get() * self.ny.get()
    }

    pub fn get_window(&self, i: usize) -> &[i16] {
        let size = self.size();
        get_dbg(&self.overlap_9_windows, (size * i)..)
    }
}

pub type OverlapsFn = unsafe fn(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    window: *const i16,
    window_pitch: NonZeroUsize,
) -> u64;

#[must_use]
pub fn select_overlaps<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> OverlapsFn {
    todo!();
    cfg_if::cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))] {
            if crate::util::has_avx2() {
                return match (size_of::<T>(), width.get(), height.get()) {
                    // (1, 4, 4) => avx2::overlaps_u8::<4, 4>,
                    // (1, 8, 4) => avx2::overlaps_u8::<8, 4>,
                    // (1, 8, 8) => avx2::overlaps_u8::<8, 8>,
                    // (1, 16, 2) => avx2::overlaps_u8::<16, 2>,
                    // (1, 16, 8) => avx2::overlaps_u8::<16, 8>,
                    // (1, 16, 16) => avx2::overlaps_u8::<16, 16>,
                    // (1, 32, 16) => avx2::overlaps_u8::<32, 16>,
                    // (1, 32, 32) => avx2::overlaps_u8::<32, 32>,
                    // (1, 64, 32) => avx2::overlaps_u8::<64, 32>,
                    // (1, 64, 64) => avx2::overlaps_u8::<64, 64>,
                    // (1, 128, 64) => avx2::overlaps_u8::<128, 64>,
                    // (1, 128, 128) => avx2::overlaps_u8::<128, 128>,
                    // (2, 4, 4) => avx2::overlaps_u16::<4, 4>,
                    // (2, 8, 4) => avx2::overlaps_u16::<8, 4>,
                    // (2, 8, 8) => avx2::overlaps_u16::<8, 8>,
                    // (2, 16, 2) => avx2::overlaps_u16::<16, 2>,
                    // (2, 16, 8) => avx2::overlaps_u16::<16, 8>,
                    // (2, 16, 16) => avx2::overlaps_u16::<16, 16>,
                    // (2, 32, 16) => avx2::overlaps_u16::<32, 16>,
                    // (2, 32, 32) => avx2::overlaps_u16::<32, 32>,
                    // (2, 64, 32) => avx2::overlaps_u16::<64, 32>,
                    // (2, 64, 64) => avx2::overlaps_u16::<64, 64>,
                    // (2, 128, 64) => avx2::overlaps_u16::<128, 64>,
                    // (2, 128, 128) => avx2::overlaps_u16::<128, 128>,
                    _ => panic!("unsupported block size for overlaps: {}x{}", width, height),
                };
            }
        }
    }

    match (size_of::<T>(), width.get(), height.get()) {
        // (1, 4, 4) => rust::overlaps_u8::<4, 4>,
        // (1, 8, 4) => rust::overlaps_u8::<8, 4>,
        // (1, 8, 8) => rust::overlaps_u8::<8, 8>,
        // (1, 16, 2) => rust::overlaps_u8::<16, 2>,
        // (1, 16, 8) => rust::overlaps_u8::<16, 8>,
        // (1, 16, 16) => rust::overlaps_u8::<16, 16>,
        // (1, 32, 16) => rust::overlaps_u8::<32, 16>,
        // (1, 32, 32) => rust::overlaps_u8::<32, 32>,
        // (1, 64, 32) => rust::overlaps_u8::<64, 32>,
        // (1, 64, 64) => rust::overlaps_u8::<64, 64>,
        // (1, 128, 64) => rust::overlaps_u8::<128, 64>,
        // (1, 128, 128) => rust::overlaps_u8::<128, 128>,
        // (2, 4, 4) => rust::overlaps_u16::<4, 4>,
        // (2, 8, 4) => rust::overlaps_u16::<8, 4>,
        // (2, 8, 8) => rust::overlaps_u16::<8, 8>,
        // (2, 16, 2) => rust::overlaps_u16::<16, 2>,
        // (2, 16, 8) => rust::overlaps_u16::<16, 8>,
        // (2, 16, 16) => rust::overlaps_u16::<16, 16>,
        // (2, 32, 16) => rust::overlaps_u16::<32, 16>,
        // (2, 32, 32) => rust::overlaps_u16::<32, 32>,
        // (2, 64, 32) => rust::overlaps_u16::<64, 32>,
        // (2, 64, 64) => rust::overlaps_u16::<64, 64>,
        // (2, 128, 64) => rust::overlaps_u16::<128, 64>,
        // (2, 128, 128) => rust::overlaps_u16::<128, 128>,
        _ => panic!("unsupported block size for overlaps: {}x{}", width, height),
    }
}

pub type ToPixelsFn = unsafe fn(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
    bits_per_sample: NonZeroU8,
) -> u64;

#[must_use]
pub fn select_to_pixels<T: Pixel>() -> ToPixelsFn {
    todo!()
}
