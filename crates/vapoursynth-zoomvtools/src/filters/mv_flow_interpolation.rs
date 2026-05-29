#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "retained for wrapper-local flow helper tests during the core Flow* migration"
    )
)]

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
mod avx2;
#[cfg(test)]
mod tests;

use std::{
    cmp::{max, min},
    num::NonZeroUsize,
};
use zoomvtools::Subpel;

use crate::{
    filters::mv_flow_shared::{ResizedVectorPair, resize_vector_pair},
    util::Pixel,
};
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;
use zoomvtools::resize::SimpleResize;

#[allow(
    dead_code,
    reason = "kept for wrapper-local flow interpolation tests during the core Flow* migration"
)]
pub(crate) struct InterpolationField {
    pub(crate) vectors: ResizedVectorPair,
    pub(crate) mask_full: Vec<u8>,
}

fn sample_plane<T: Pixel>(
    plane: &[T],
    stride: usize,
    origin_offset: isize,
    x: usize,
    y: usize,
    vx: i32,
    vy: i32,
    pel: Subpel,
) -> i32 {
    let pel_log = pel.log();
    let index = origin_offset
        + (((y * stride) << pel_log) as isize)
        + ((x << pel_log) as isize)
        + vy as isize * stride as isize
        + vx as isize;
    let index = usize::try_from(index).expect("flow sample index must stay in padded plane");
    <T as num_traits::AsPrimitive<i32>>::as_(*semisafe_get(plane, index))
}

#[allow(
    dead_code,
    reason = "kept for wrapper-local flow interpolation tests during the core Flow* migration"
)]
pub(crate) fn resize_interpolation_field(
    upsizer: &SimpleResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    height: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
    mask_small: &[u8],
) -> InterpolationField {
    let vectors = resize_vector_pair(upsizer, blk_stride, vec_pitch, height, vx_small, vy_small);
    let mask_full = upsizer.resize_u8_to_vec(vec_pitch, mask_small, blk_stride, false);
    InterpolationField { vectors, mask_full }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub fn flow_inter_simple<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
    if width >= 8 && crate::util::has_avx2() {
        // PERF: 70% faster than scalar code
        // SAFETY: CPU feature check and width guard satisfy AVX2 kernel preconditions.
        unsafe {
            return avx2::flow_inter_simple(
                dst,
                dst_stride,
                backward,
                backward_stride,
                backward_origin_offset,
                forward,
                forward_stride,
                forward_origin_offset,
                vx_full_b,
                vx_full_f,
                vy_full_b,
                vy_full_f,
                mask_b,
                mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
        }
    }

    flow_inter_simple_rust(
        dst,
        dst_stride,
        backward,
        backward_stride,
        backward_origin_offset,
        forward,
        forward_stride,
        forward_origin_offset,
        vx_full_b,
        vx_full_f,
        vy_full_b,
        vy_full_f,
        mask_b,
        mask_f,
        vector_pitch,
        width,
        height,
        time256,
        pel,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub(super) fn flow_inter_simple_rust<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;
            let value = if time256 == 128 {
                let dst_f = sample_plane(
                    forward,
                    forward_stride,
                    forward_origin_offset,
                    x,
                    y,
                    (*semisafe_get(vx_full_f, vector_index) as i32) >> 1,
                    (*semisafe_get(vy_full_f, vector_index) as i32) >> 1,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*semisafe_get(vx_full_b, vector_index) as i32) >> 1,
                    (*semisafe_get(vy_full_b, vector_index) as i32) >> 1,
                    pel,
                );
                ((((dst_f + dst_b) << 8)
                    + (dst_b - dst_f)
                        * (*semisafe_get(mask_f, vector_index) as i32
                            - *semisafe_get(mask_b, vector_index) as i32))
                    >> 9) as u32
            } else {
                let dst_f = sample_plane(
                    forward,
                    forward_stride,
                    forward_origin_offset,
                    x,
                    y,
                    (*semisafe_get(vx_full_f, vector_index) as i32 * time256) >> 8,
                    (*semisafe_get(vy_full_f, vector_index) as i32 * time256) >> 8,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*semisafe_get(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    (*semisafe_get(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    pel,
                );
                ((((dst_f * (255 - *semisafe_get(mask_f, vector_index) as i32)
                    + dst_b * *semisafe_get(mask_f, vector_index) as i32
                    + 255)
                    >> 8)
                    * (256 - time256)
                    + ((dst_b * (255 - *semisafe_get(mask_b, vector_index) as i32)
                        + dst_f * *semisafe_get(mask_b, vector_index) as i32
                        + 255)
                        >> 8)
                        * time256)
                    >> 8) as u32
            };
            *semisafe_get_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub fn flow_inter<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
    if width >= 8 && crate::util::has_avx2() {
        // PERF: 70% faster than scalar code
        // SAFETY: CPU feature check and width guard satisfy AVX2 kernel preconditions.
        unsafe {
            return avx2::flow_inter(
                dst,
                dst_stride,
                backward,
                backward_stride,
                backward_origin_offset,
                forward,
                forward_stride,
                forward_origin_offset,
                vx_full_b,
                vx_full_f,
                vy_full_b,
                vy_full_f,
                mask_b,
                mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
        }
    }

    flow_inter_rust(
        dst,
        dst_stride,
        backward,
        backward_stride,
        backward_origin_offset,
        forward,
        forward_stride,
        forward_origin_offset,
        vx_full_b,
        vx_full_f,
        vy_full_b,
        vy_full_f,
        mask_b,
        mask_f,
        vector_pitch,
        width,
        height,
        time256,
        pel,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub(super) fn flow_inter_rust<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;
            let vx_f = (*semisafe_get(vx_full_f, vector_index) as i32 * time256) >> 8;
            let vy_f = (*semisafe_get(vy_full_f, vector_index) as i32 * time256) >> 8;
            let dst_f = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                vx_f,
                vy_f,
                pel,
            ) as i64;
            let dst_f0 = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            ) as i64;

            let vx_b = (*semisafe_get(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let vy_b = (*semisafe_get(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                vx_b,
                vy_b,
                pel,
            ) as i64;
            let dst_b0 = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            ) as i64;

            let mask_f = *semisafe_get(mask_f, vector_index) as i64;
            let mask_b = *semisafe_get(mask_b, vector_index) as i64;
            let mixed_f = (dst_f * (256 - mask_f)
                + ((mask_f * (dst_b * (256 - mask_b) + mask_b * dst_f0) + 256) >> 8)
                + 256)
                >> 8;
            let mixed_b = (dst_b * (256 - mask_b)
                + ((mask_b * (dst_f * (256 - mask_f) + mask_f * dst_b0) + 256) >> 8)
                + 256)
                >> 8;
            let value = (((mixed_f * (256 - i64::from(time256)) + mixed_b * i64::from(time256))
                >> 8)
                - 1) as u32;
            *semisafe_get_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub fn flow_inter_extra<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
    vx_full_bb: &[i16],
    vx_full_ff: &[i16],
    vy_full_bb: &[i16],
    vy_full_ff: &[i16],
) {
    #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
    if width >= 8 && crate::util::has_avx2() {
        // PERF: 70% faster than scalar code
        // SAFETY: CPU feature check and width guard satisfy AVX2 kernel preconditions.
        unsafe {
            return avx2::flow_inter_extra(
                dst,
                dst_stride,
                backward,
                backward_stride,
                backward_origin_offset,
                forward,
                forward_stride,
                forward_origin_offset,
                vx_full_b,
                vx_full_f,
                vy_full_b,
                vy_full_f,
                mask_b,
                mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
                vx_full_bb,
                vx_full_ff,
                vy_full_bb,
                vy_full_ff,
            );
        }
    }

    flow_inter_extra_rust(
        dst,
        dst_stride,
        backward,
        backward_stride,
        backward_origin_offset,
        forward,
        forward_stride,
        forward_origin_offset,
        vx_full_b,
        vx_full_f,
        vy_full_b,
        vy_full_f,
        mask_b,
        mask_f,
        vector_pitch,
        width,
        height,
        time256,
        pel,
        vx_full_bb,
        vx_full_ff,
        vy_full_bb,
        vy_full_ff,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
pub(super) fn flow_inter_extra_rust<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
    vx_full_bb: &[i16],
    vx_full_ff: &[i16],
    vy_full_bb: &[i16],
    vy_full_ff: &[i16],
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;

            let dst_f = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                (*semisafe_get(vx_full_f, vector_index) as i32 * time256) >> 8,
                (*semisafe_get(vy_full_f, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_ff = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                (*semisafe_get(vx_full_ff, vector_index) as i32 * time256) >> 8,
                (*semisafe_get(vy_full_ff, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*semisafe_get(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                (*semisafe_get(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );
            let dst_bb = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*semisafe_get(vx_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                (*semisafe_get(vy_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );

            let min_fb = min(dst_b, dst_f);
            let max_fb = max(dst_b, dst_f);
            let median_bb = max(min_fb, min(dst_bb, max_fb));
            let median_ff = max(min_fb, min(dst_ff, max_fb));
            let mask_f = *semisafe_get(mask_f, vector_index) as i32;
            let mask_b = *semisafe_get(mask_b, vector_index) as i32;
            let value = ((((median_bb * mask_f + dst_f * (256 - mask_f) + 256) >> 8)
                * (256 - time256)
                + ((median_ff * mask_b + dst_b * (256 - mask_b) + 256) >> 8) * time256)
                >> 8)
                - 1;
            *semisafe_get_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value as u32);
        }
    }
}
