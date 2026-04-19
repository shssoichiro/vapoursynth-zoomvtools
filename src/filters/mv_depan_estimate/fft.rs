//! FFT-domain helpers for `DepanEstimate`.
//!
//! Port of standalone C helpers in `vapoursynth-mvtools/src/MVDepan.cpp`:
//! - `frame_data2d` -> [`frame_data2d`]
//! - `mult_conj_data2d` -> [`mult_conj_data2d`]
//! - `get_motion_vector` -> [`get_motion_vector`]
//! - `get_plane_fft` -> [`get_plane_fft`]
//! - `showcorrelation` -> [`showcorrelation`]
//!
//! TODO(SIMD): C implementation has no SIMD intrinsics (only manual 2x unroll
//! in `mult_conj_data2d`). AVX2/FMA candidates are `mult_conj_data2d` and
//! max-search loops in `get_motion_vector`.

use anyhow::Result;
use fftw::plan::R2CPlan;
use fftw::types::c32;
use num_traits::NumCast;

use crate::util::{PixelIntOrFloat, get_dbg, get_dbg_mut};

/// Output of [`get_motion_vector`].
#[derive(Debug, Clone, Copy)]
pub struct MotionVectorResult {
    pub dx: f32,
    pub dy: f32,
    /// Trust score scaled to 0..100.
    pub trust: f32,
}

/// Pack a `winx x winy` window of a pixel plane into FFTW real-input buffer.
///
/// Mirrors `frame_data2d` (`MVDepan.cpp:651-678`). `src_pitch_pixels` is in
/// pixel units (not bytes).
///
/// CONTRACT: `realdata.len() >= winx * winy` and source ranges
/// are valid.
/// TODO(SIMD): no C intrinsics; inner loop is copy+cast.
pub fn frame_data2d<T: PixelIntOrFloat>(
    src: &[T],
    src_pitch_pixels: usize,
    realdata: &mut [f32],
    winx: usize,
    winy: usize,
    winleft: usize,
    wintop: usize,
) {
    for row in 0..winy {
        let src_row_start = (wintop + row) * src_pitch_pixels + winleft;
        let src_row = get_dbg(get_dbg(src, src_row_start..), ..winx);
        let dst_row_start = row * winx;
        let dst_row = get_dbg_mut(get_dbg_mut(realdata, dst_row_start..), ..winx);
        for (f, p) in dst_row.iter_mut().zip(src_row.iter()) {
            *f = (*p).as_();
        }
    }
}

/// Runs forward R2C FFT on source-plane window into `fftout`.
///
/// Mirrors `get_plane_fft` (`MVDepan.cpp:886-892`).
/// TODO(SIMD): delegates to FFTW.
pub fn get_plane_fft<T, P>(
    src: &[T],
    src_pitch_pixels: usize,
    real_scratch: &mut [f32],
    fftout: &mut [c32],
    winx: usize,
    winy: usize,
    winleft: usize,
    wintop: usize,
    plan: &mut P,
) -> Result<()>
where
    T: PixelIntOrFloat,
    P: R2CPlan<Real = f32, Complex = c32>,
{
    frame_data2d(
        src,
        src_pitch_pixels,
        real_scratch,
        winx,
        winy,
        winleft,
        wintop,
    );
    plan.r2c(real_scratch, fftout).map_err(anyhow::Error::from)
}

/// Pointwise complex-conjugate multiply `fftnext * conj(fftsrc)` into `mult`.
///
/// Mirrors `mult_conj_data2d` (`MVDepan.cpp:681-697`).
/// TODO(SIMD): C uses manual unroll only; AVX2 candidate.
#[allow(
    clippy::suboptimal_flops,
    reason = "preserve C arithmetic structure for parity"
)]
pub fn mult_conj_data2d(
    fftnext: &[c32],
    fftsrc: &[c32],
    mult: &mut [c32],
    winx: usize,
    winy: usize,
) {
    let nx = winx / 2 + 1;
    let total = winy * nx;
    // INVARIANT: total even because winy is power-of-two from constructor.
    for k in 0..total {
        let n = *get_dbg(fftnext, k);
        let s = *get_dbg(fftsrc, k);
        let re = n.re * s.re + n.im * s.im;
        let im = n.re * s.im - n.im * s.re;
        *get_dbg_mut(mult, k) = c32::new(re, im);
    }
}

/// Finds peak of correlation surface and refines to sub-pixel motion.
///
/// Mirrors `get_motion_vector` (`MVDepan.cpp:700-883`).
/// TODO(SIMD): max-search loops are reduction candidates.
#[allow(clippy::too_many_arguments, reason = "parity with C signature")]
#[allow(
    clippy::suboptimal_flops,
    reason = "preserve C arithmetic structure for parity"
)]
pub fn get_motion_vector(
    correl: &[f32],
    winx: usize,
    winy: usize,
    trust_limit: f32,
    dxmax: usize,
    dymax: usize,
    stab: f32,
    fieldbased: bool,
    top_field: bool,
    pixaspect: f32,
) -> MotionVectorResult {
    let row = |j: usize| -> &[f32] {
        let start = j * winx;
        get_dbg(get_dbg(correl, start..), ..winx)
    };

    let mut correl_max = *get_dbg(correl, 0);
    let mut correl_mean = 0.0_f32;
    let mut count = 0_u32;
    let mut imax = 0_usize;
    let mut jmax = 0_usize;

    let accumulate = |j: usize,
                      imax: &mut usize,
                      jmax: &mut usize,
                      correl_max: &mut f32,
                      correl_mean: &mut f32,
                      count: &mut u32,
                      i_range: std::ops::Range<usize>| {
        let r = row(j);
        for i in i_range {
            let cur = *get_dbg(r, i);
            *correl_mean += cur;
            *count += 1;
            if *correl_max < cur {
                *correl_max = cur;
                *imax = i;
                *jmax = j;
            }
        }
    };

    for j in 0..=dymax {
        accumulate(
            j,
            &mut imax,
            &mut jmax,
            &mut correl_max,
            &mut correl_mean,
            &mut count,
            0..dxmax + 1,
        );
        accumulate(
            j,
            &mut imax,
            &mut jmax,
            &mut correl_max,
            &mut correl_mean,
            &mut count,
            winx - dxmax..winx,
        );
    }
    for j in winy - dymax..winy {
        accumulate(
            j,
            &mut imax,
            &mut jmax,
            &mut correl_max,
            &mut correl_mean,
            &mut count,
            0..dxmax + 1,
        );
        accumulate(
            j,
            &mut imax,
            &mut jmax,
            &mut correl_max,
            &mut correl_mean,
            &mut count,
            winx - dxmax..winx,
        );
    }

    let denom = count as f32;
    let mut correl_mean = correl_mean / denom;
    let area = (winx * winy) as f32;
    correl_max /= area;
    correl_mean /= area;

    let mut trust = (correl_max - correl_mean) * 100.0 / (correl_max + 0.1);

    let dx_i = if imax * 2 < winx {
        imax as i32
    } else {
        imax as i32 - winx as i32
    };
    let dy_i = if jmax * 2 < winy {
        jmax as i32
    } else {
        jmax as i32 - winy as i32
    };

    trust *= (dxmax as f32 + 1.0) / (dxmax as f32 + 1.0 + stab * dx_i.unsigned_abs() as f32)
        * (dymax as f32 + 1.0)
        / (dymax as f32 + 1.0 + stab * dy_i.unsigned_abs() as f32);

    if trust < trust_limit {
        return MotionVectorResult {
            dx: 0.0,
            dy: 0.0,
            trust,
        };
    }

    let imaxp1 = if imax + 1 < winx {
        imax + 1
    } else {
        imax + 1 - winx
    };
    let imaxm1 = if imax >= 1 { imax - 1 } else { imax + winx - 1 };
    let jmaxp1 = if jmax + 1 < winy {
        jmax + 1
    } else {
        jmax + 1 - winy
    };
    let jmaxm1 = if jmax >= 1 { jmax - 1 } else { jmax + winy - 1 };

    let c_at = |j: usize, i: usize| -> f32 { *get_dbg(row(j), i) };

    let f1_x = (c_at(jmax, imaxp1) - c_at(jmax, imaxm1)) / 2.0;
    let f2_x = c_at(jmax, imaxp1) + c_at(jmax, imaxm1) - c_at(jmax, imax) * 2.0;
    let mut xadd = if f2_x == 0.0 {
        0.0
    } else {
        let v = -f1_x / f2_x;
        v.clamp(-1.0, 1.0)
    };
    if (dx_i as f32 + xadd).abs() > dxmax as f32 {
        xadd = 0.0;
    }

    let f1_y = (c_at(jmaxp1, imax) - c_at(jmaxm1, imax)) / 2.0;
    let f2_y = c_at(jmaxp1, imax) + c_at(jmaxm1, imax) - c_at(jmax, imax) * 2.0;
    let mut yadd = if f2_y == 0.0 {
        0.0
    } else {
        let v = -f1_y / f2_y;
        v.clamp(-1.0, 1.0)
    };
    if (dy_i as f32 + yadd).abs() > dymax as f32 {
        yadd = 0.0;
    }

    let (yadd_final, dy_final) = if fieldbased {
        let bias = if top_field { 0.5 } else { -0.5 };
        ((yadd + bias) * 2.0, dy_i * 2)
    } else {
        (yadd, dy_i)
    };

    let mut fdx = dx_i as f32 + xadd;
    let mut fdy = dy_final as f32 + yadd_final;
    fdy /= pixaspect;

    if fdx.abs() < 0.01 {
        fdx = 0.011;
    }

    MotionVectorResult {
        dx: fdx,
        dy: fdy,
        trust,
    }
}

/// Normalize correlation surface into plane-0 pixels for debug output.
///
/// Mirrors `showcorrelation` (`MVDepan.cpp:895-953`) for `u8`, `u16`, `f32`.
/// TODO(SIMD): no C intrinsics.
pub fn showcorrelation<T: PixelIntOrFloat + NumCast>(
    correl: &[f32],
    winx: usize,
    winy: usize,
    dstp: &mut [T],
    dst_pitch_pixels: usize,
    winleft: usize,
    wintop: usize,
    pixel_max: u32,
) {
    let (correl_min, correl_max) = correl_extrema(correl, winx, winy, winx);
    let span = (correl_max - correl_min).max(f32::EPSILON);
    let pixel_max_f = pixel_max as f32;
    let norm = pixel_max_f / span;

    for j in 0..winy {
        let src_row = get_dbg(get_dbg(correl, j * winx..), ..winx);
        let dst_row_start = (wintop + j) * dst_pitch_pixels + winleft;
        let dst_row = get_dbg_mut(get_dbg_mut(dstp, dst_row_start..), ..winx);
        for (c, d) in src_row.iter().zip(dst_row.iter_mut()) {
            let v = ((*c - correl_min) * norm).clamp(0.0, pixel_max_f);
            *d = num_traits::cast::<f32, T>(v).unwrap_or_default();
        }
    }
}

fn correl_extrema(correl: &[f32], winx: usize, winy: usize, row_stride: usize) -> (f32, f32) {
    let first = *get_dbg(correl, 0);
    let mut mn = first;
    let mut mx = first;
    for j in 0..winy {
        let src_row = get_dbg(get_dbg(correl, j * row_stride..), ..winx);
        for &cur in src_row {
            if cur < mn {
                mn = cur;
            }
            if cur > mx {
                mx = cur;
            }
        }
    }
    (mn, mx)
}
