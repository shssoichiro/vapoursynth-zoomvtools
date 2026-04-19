//! Pure-math affine-transform helpers for DepanAnalyse.
//!
//! Mirrors the five static C functions in MVDepan.cpp:
//! `setNull`, `transform2motion`, `inversetransform`, `TrasformUpdate`,
//! and `RejectBadBlocks`.  No frame I/O; all functions are pure or operate
//! on caller-owned slices.

use crate::util::{get_dbg, get_dbg_mut};

/// Affine transform: maps `(x, y)` → `(dxc + dxx*x + dxy*y, dyc + dyx*x + dyy*y)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Transform {
    pub dxc: f32,
    pub dxx: f32,
    pub dxy: f32,
    pub dyc: f32,
    pub dyx: f32,
    pub dyy: f32,
}

/// Returns the identity ("null") transform: no translation, no rotation, zoom = 1.
///
/// Mirrors C `setNull` (MVDepan.cpp lines 76-85).
pub(super) const fn set_null() -> Transform {
    Transform {
        dxc: 0.0,
        dxx: 1.0,
        dxy: 0.0,
        dyc: 0.0,
        dyx: 0.0,
        dyy: 1.0,
    }
}

/// Converts an affine transform to camera-motion scalars.
///
/// Returns `(dx, dy, rot_degrees, zoom)`.
///
/// - `forward`: `true` for forward vectors; `false` for backward.
/// - `pixaspect`: pixel aspect ratio, already divided by `n_fields`.
///
/// Mirrors C `transform2motion` (MVDepan.cpp lines 88-122).
pub(super) fn transform_to_motion(
    tr: &Transform,
    forward: bool,
    xcenter: f32,
    ycenter: f32,
    pixaspect: f32,
) -> (f32, f32, f32, f32) {
    let rotradian = -(pixaspect * tr.dxy / tr.dxx).atan();
    let rot = rotradian.to_degrees();
    let sinus = rotradian.sin();
    let cosinus = rotradian.cos();
    let zoom = tr.dxx / cosinus;

    let (dx, dy) = if forward {
        // RATIONALE: forward motion formula from C line 99-100.
        // Computed inside-out with mul_add to avoid separate add/multiply steps.
        let dx = (-xcenter)
            .mul_add(cosinus, ycenter / pixaspect * sinus)
            .mul_add(-zoom, tr.dxc - xcenter);
        let dy = ((-ycenter) / pixaspect)
            .mul_add(cosinus, (-xcenter) * sinus)
            .mul_add(-zoom, tr.dyc / pixaspect - ycenter / pixaspect);
        (dx, dy)
    } else {
        // RATIONALE: backward coefficients derived by solving the forward equations
        // for dx and dy. See C comment block at MVDepan.cpp lines 104-120.
        let a_dx = (tr.dxc / zoom).mul_add(cosinus, tr.dyc / zoom / pixaspect * sinus);
        let b_dx = (xcenter / zoom).mul_add(-cosinus, a_dx);
        let dx = (ycenter / zoom / pixaspect).mul_add(-sinus, b_dx + xcenter);

        let a_dy = (-tr.dxc / zoom).mul_add(sinus, tr.dyc / zoom / pixaspect * cosinus);
        let b_dy = (xcenter / zoom).mul_add(sinus, a_dy);
        let dy = (ycenter / zoom / pixaspect).mul_add(-cosinus, b_dy + ycenter / pixaspect);
        (dx, dy)
    };

    (dx, dy, rot, zoom)
}

/// Computes the inverse of transform `ta` so that `inverse(ta) ∘ ta = identity`.
///
/// Mirrors C `inversetransform` (MVDepan.cpp lines 128-142).
pub(super) fn inverse_transform(ta: &Transform) -> Transform {
    let pixaspect = if ta.dxy != 0.0 {
        (-ta.dyx / ta.dxy).sqrt()
    } else {
        1.0
    };

    let dxx = ta.dxx
        / ta.dxx
            .mul_add(ta.dxx, ta.dxy * ta.dxy * pixaspect * pixaspect);
    let dyy = dxx;
    let dxy = -dxx * ta.dxy / ta.dxx;
    let dyx = -dxy * pixaspect * pixaspect;
    let dxc = (-dxx).mul_add(ta.dxc, -(dxy * ta.dyc));
    let dyc = (-dyx).mul_add(ta.dxc, -(dyy * ta.dyc));

    Transform {
        dxc,
        dxx,
        dxy,
        dyc,
        dyx,
        dyy,
    }
}

/// Performs one gradient-descent step to fit the transform to block motion data.
///
/// Modifies `tr` in place; returns the RMS fitting error after the step.
///
/// - `if_zoom1`: whether to update the zoom component.
/// - `if_rot1`: whether to update the rotation component.
/// - `pixaspect`: pixel aspect ratio (already divided by `n_fields`).
///
/// Mirrors C `TrasformUpdate` (MVDepan.cpp lines 145-199).
#[allow(clippy::too_many_arguments)]
pub(super) fn transform_update(
    tr: &mut Transform,
    block_dx: &[f32],
    block_dy: &[f32],
    block_x: &[i32],
    block_y: &[i32],
    block_weight: &[f32],
    nblk_x: usize,
    nblk_y: usize,
    safety: f32,
    if_zoom1: bool,
    if_rot1: bool,
    pixaspect: f32,
) -> f32 {
    let n = nblk_x * nblk_y;

    let mut deriv_dxc = 0.0_f32;
    let mut deriv_dxx = 0.0_f32;
    let mut deriv_dxy = 0.0_f32;
    let mut deriv_dyc = 0.0_f32;
    let mut deriv_dyx = 0.0_f32;
    let mut deriv_dyy = 0.0_f32;

    // INVARIANT: norm, x2, y2, error2 start at 0.1 (C code uses this small bias
    // to avoid division by zero when all block weights are zero).
    let mut norm = 0.1_f32;
    let mut x2 = 0.1_f32;
    let mut y2 = 0.1_f32;
    let mut error2 = 0.1_f32;

    for i in 0..n {
        let bw = *get_dbg(block_weight, i);
        let bx = *get_dbg(block_x, i) as f32;
        let by = *get_dbg(block_y, i) as f32;

        let xdif = tr.dxy.mul_add(by, tr.dxx.mul_add(bx, tr.dxc)) - bx - *get_dbg(block_dx, i);
        deriv_dxc += 2.0 * xdif * bw;
        if if_zoom1 {
            deriv_dxx += 2.0 * bx * xdif * bw;
        }
        if if_rot1 {
            deriv_dxy += 2.0 * by * xdif * bw;
        }

        let ydif = tr.dyy.mul_add(by, tr.dyx.mul_add(bx, tr.dyc)) - by - *get_dbg(block_dy, i);
        deriv_dyc += 2.0 * ydif * bw;
        if if_rot1 {
            deriv_dyx += 2.0 * bx * ydif * bw;
        }
        if if_zoom1 {
            deriv_dyy += 2.0 * by * ydif * bw;
        }

        norm += bw;
        x2 += bx * bx * bw;
        y2 += by * by * bw;
        error2 += xdif.mul_add(xdif, ydif * ydif) * bw;
    }

    // RATIONALE: extra denominator factors (1.5, 3.0) are "additional safety factors"
    // present in the original C code to damp the gradient step on rotation/zoom.
    deriv_dxc /= norm * 2.0;
    deriv_dxx /= x2 * 2.0 * 1.5;
    deriv_dxy /= y2 * 2.0 * 3.0;
    deriv_dyc /= norm * 2.0;
    deriv_dyx /= x2 * 2.0 * 3.0;
    deriv_dyy /= y2 * 2.0 * 1.5;

    error2 /= norm;
    let error1 = error2.sqrt();

    tr.dxc -= safety * deriv_dxc;
    if if_zoom1 {
        // RATIONALE: symmetric update couples the x and y zoom so that
        // tr.dxx == tr.dyy is maintained (isotropic zoom constraint).
        tr.dxx -= safety * 0.5 * (deriv_dxx + deriv_dyy);
    }
    // RATIONALE: rotation update couples dxy and dyx via pixaspect^2 to
    // preserve the constraint tr.dyx == -pixaspect^2 * tr.dxy.
    tr.dxy -= safety * 0.5 * (deriv_dxy - deriv_dyx / (pixaspect * pixaspect));
    tr.dyc -= safety * deriv_dyc;
    if if_zoom1 {
        tr.dyy = tr.dxx;
    }
    tr.dyx = -pixaspect * pixaspect * tr.dxy;

    error1
}

/// Resets the weight of blocks that are outliers, near frame borders, heavily
/// scene-changed, or globally inconsistent with the current transform.
///
/// RATIONALE (C OOB fix): The C `RejectBadBlocks` guards the neighbour-average
/// dx branch only on `i > 0 && i < nBlkX - 1`, and the dy branch only on
/// `j > 0 && j < nBlkY - 1`. However, both branches access all eight neighbours
/// including `blockDx[n ± 1 ± nBlkX]`, which require valid rows above and below.
/// When `ignoredBorder == 0` (mask supplied) and j == 0 or j == nBlkY-1, those
/// accesses are out-of-bounds, most likely causing the observed C segfault.
/// The Rust port adds explicit `j > 0 && j < nblk_y - 1` guards to BOTH
/// neighbour-average branches, short-circuiting to "keep weight" on row borders.
#[allow(clippy::too_many_arguments)]
pub(super) fn reject_bad_blocks(
    tr: &Transform,
    block_dx: &[f32],
    block_dy: &[f32],
    block_sad: &[i64],
    block_x: &[i32],
    block_y: &[i32],
    block_weight: &mut [f32],
    nblk_x: usize,
    nblk_y: usize,
    wrong_dif: f32,
    global_dif: f32,
    thscd1: u64,
    zero_weight: f32,
    block_weight_mask: &[f32],
    ignored_border: usize,
) {
    for j in 0..nblk_y {
        for i in 0..nblk_x {
            let n = j * nblk_x + i;
            let bx = *get_dbg(block_x, n) as f32;
            let by = *get_dbg(block_y, n) as f32;
            let w = get_dbg_mut(block_weight, n);

            if i < ignored_border
                || i >= nblk_x.saturating_sub(ignored_border)
                || j < ignored_border
                || j >= nblk_y.saturating_sub(ignored_border)
            {
                // Disable blocks near frame borders.
                *w = 0.0;
            } else if *get_dbg(block_sad, n) > thscd1 as i64 {
                // Disable blocks with large SAD (likely scene change).
                *w = 0.0;
            } else if i > 0
                && i < nblk_x - 1
                && j > 0
                && j < nblk_y - 1
                && ((*get_dbg(block_dx, n - 1 - nblk_x)
                    + *get_dbg(block_dx, n - nblk_x)
                    + *get_dbg(block_dx, n + 1 - nblk_x)
                    + *get_dbg(block_dx, n - 1)
                    + *get_dbg(block_dx, n + 1)
                    + *get_dbg(block_dx, n - 1 + nblk_x)
                    + *get_dbg(block_dx, n + nblk_x)
                    + *get_dbg(block_dx, n + 1 + nblk_x))
                    / 8.0
                    - *get_dbg(block_dx, n))
                .abs()
                    > wrong_dif
            {
                // Disable blocks whose dx deviates significantly from the 8-neighbour average.
                *w = 0.0;
            } else if i > 0
                && i < nblk_x - 1
                && j > 0
                && j < nblk_y - 1
                && ((*get_dbg(block_dy, n - 1 - nblk_x)
                    + *get_dbg(block_dy, n - nblk_x)
                    + *get_dbg(block_dy, n + 1 - nblk_x)
                    + *get_dbg(block_dy, n - 1)
                    + *get_dbg(block_dy, n + 1)
                    + *get_dbg(block_dy, n - 1 + nblk_x)
                    + *get_dbg(block_dy, n + nblk_x)
                    + *get_dbg(block_dy, n + 1 + nblk_x))
                    / 8.0
                    - *get_dbg(block_dy, n))
                .abs()
                    > wrong_dif
            {
                // Disable blocks whose dy deviates significantly from the 8-neighbour average.
                *w = 0.0;
            } else if (tr.dxy.mul_add(by, tr.dxx.mul_add(bx, tr.dxc)) - bx - *get_dbg(block_dx, n))
                .abs()
                > global_dif
            {
                // Disable blocks inconsistent with the global transform (dx).
                *w = 0.0;
            } else if (tr.dyy.mul_add(by, tr.dyx.mul_add(bx, tr.dyc)) - by - *get_dbg(block_dy, n))
                .abs()
                > global_dif
            {
                // Disable blocks inconsistent with the global transform (dy).
                *w = 0.0;
            } else if *get_dbg(block_dx, n) == 0.0 && *get_dbg(block_dy, n) == 0.0 {
                *w = zero_weight * *get_dbg(block_weight_mask, n);
            } else {
                *w = *get_dbg(block_weight_mask, n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_null_is_identity() {
        let tr = set_null();
        assert_eq!(tr.dxc, 0.0);
        assert_eq!(tr.dxx, 1.0);
        assert_eq!(tr.dxy, 0.0);
        assert_eq!(tr.dyc, 0.0);
        assert_eq!(tr.dyx, 0.0);
        assert_eq!(tr.dyy, 1.0);
    }

    #[test]
    fn inverse_of_null_is_null() {
        let null = set_null();
        let inv = inverse_transform(&null);
        assert!((inv.dxc).abs() < 1e-6, "dxc: {}", inv.dxc);
        assert!((inv.dxx - 1.0).abs() < 1e-6, "dxx: {}", inv.dxx);
        assert!((inv.dxy).abs() < 1e-6, "dxy: {}", inv.dxy);
        assert!((inv.dyc).abs() < 1e-6, "dyc: {}", inv.dyc);
        assert!((inv.dyx).abs() < 1e-6, "dyx: {}", inv.dyx);
        assert!((inv.dyy - 1.0).abs() < 1e-6, "dyy: {}", inv.dyy);
    }

    #[test]
    fn transform_update_on_null_data_yields_near_zero_error() {
        // All blocks report zero motion from positions spread in a 2×2 grid.
        // The identity transform perfectly fits zero motion; error reflects bias floor.
        let n = 4;
        let block_dx = vec![0.0_f32; n];
        let block_dy = vec![0.0_f32; n];
        let block_x = vec![10_i32, 20, 10, 20];
        let block_y = vec![10_i32, 10, 20, 20];
        let block_weight = vec![1.0_f32; n];

        let mut tr = set_null();
        let error = transform_update(
            &mut tr,
            &block_dx,
            &block_dy,
            &block_x,
            &block_y,
            &block_weight,
            2,
            2,
            1.0,
            true,
            true,
            1.0,
        );
        // RATIONALE: The accumulator initialises with bias 0.1 (matching C), so
        // even for a perfect fit the RMS floor is sqrt(0.1 / (0.1 + n)) ≈ 0.16.
        // Assert the error does not exceed that floor by more than a small margin.
        assert!(
            error < 0.2,
            "error should be near the bias floor for zero motion fit; got {error}"
        );
    }

    #[test]
    fn reject_bad_blocks_ignored_border_zeros_correct_blocks() {
        // 3×3 block grid; ignored_border=1 → only center block (index 4) is kept.
        let n = 9;
        let block_dx = vec![0.0_f32; n];
        let block_dy = vec![0.0_f32; n];
        let block_sad = vec![0_i64; n];
        let block_x = vec![10_i32; n];
        let block_y = vec![10_i32; n];
        let mut block_weight = vec![1.0_f32; n];
        let block_weight_mask = vec![1.0_f32; n];
        let tr = set_null();

        reject_bad_blocks(
            &tr,
            &block_dx,
            &block_dy,
            &block_sad,
            &block_x,
            &block_y,
            &mut block_weight,
            3,
            3,
            100.0,
            1000.0,
            9999,
            0.05,
            &block_weight_mask,
            1, // ignored_border
        );

        for (idx, &w) in block_weight.iter().enumerate() {
            if idx == 4 {
                // Center block: dx==0 && dy==0 → gets zero_weight * mask_weight.
                assert!(
                    (w - 0.05).abs() < 1e-6,
                    "center block should have zero_weight (0.05); got {w}"
                );
            } else {
                assert_eq!(w, 0.0, "border block {idx} should be zeroed");
            }
        }
    }

    #[test]
    fn reject_bad_blocks_j_equals_zero_does_not_panic_with_mask() {
        // Regression test: when ignored_border=0 (mask supplied) and j=0 or
        // j=nblk_y-1, the C code accesses blockDx[n - 1 - nBlkX] out of bounds.
        // The Rust port adds j bounds guards to prevent this; this test verifies
        // no panic occurs on a 4×3 grid with ignored_border=0.
        let nblk_x = 4;
        let nblk_y = 3;
        let n = nblk_x * nblk_y;
        let block_dx = vec![1.0_f32; n];
        let block_dy = vec![1.0_f32; n];
        let block_sad = vec![0_i64; n];
        let block_x = vec![10_i32; n];
        let block_y = vec![10_i32; n];
        let mut block_weight = vec![1.0_f32; n];
        let block_weight_mask = vec![1.0_f32; n];
        let tr = set_null();

        reject_bad_blocks(
            &tr,
            &block_dx,
            &block_dy,
            &block_sad,
            &block_x,
            &block_y,
            &mut block_weight,
            nblk_x,
            nblk_y,
            0.01, // tight wrong_dif; neighbouring blocks are identical → should not trigger
            1000.0,
            9999,
            0.05,
            &block_weight_mask,
            0, // ignored_border=0 (mask scenario)
        );
        // Must complete without panic. Values are not asserted since the test
        // purpose is solely regression coverage for the C OOB bug.
    }
}
