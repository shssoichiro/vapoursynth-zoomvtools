#[cfg(test)]
mod tests;

use std::{
    cmp::{max, min},
    num::NonZeroUsize,
};

use crate::{
    filters::mv_flow_shared::{ResizedVectorPair, resize_vector_pair},
    params::Subpel,
    resize::SimpleResize,
    util::{Pixel, get_dbg, get_dbg_mut},
};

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
    <T as num_traits::AsPrimitive<i32>>::as_(*get_dbg(plane, index))
}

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
    let mut mask_full = vec![0u8; vec_pitch.get() * height.get()];
    upsizer.resize_u8(&mut mask_full, vec_pitch, mask_small, blk_stride, false);
    InterpolationField { vectors, mask_full }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInterSimple kernels.
pub(crate) fn flow_inter_simple<T: Pixel>(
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
                    (*get_dbg(vx_full_f, vector_index) as i32) >> 1,
                    (*get_dbg(vy_full_f, vector_index) as i32) >> 1,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_b, vector_index) as i32) >> 1,
                    (*get_dbg(vy_full_b, vector_index) as i32) >> 1,
                    pel,
                );
                ((((dst_f + dst_b) << 8)
                    + (dst_b - dst_f)
                        * (*get_dbg(mask_f, vector_index) as i32
                            - *get_dbg(mask_b, vector_index) as i32))
                    >> 9) as u32
            } else {
                let dst_f = sample_plane(
                    forward,
                    forward_stride,
                    forward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8,
                    (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    pel,
                );
                ((((dst_f * (255 - *get_dbg(mask_f, vector_index) as i32)
                    + dst_b * *get_dbg(mask_f, vector_index) as i32
                    + 255)
                    >> 8)
                    * (256 - time256)
                    + ((dst_b * (255 - *get_dbg(mask_b, vector_index) as i32)
                        + dst_f * *get_dbg(mask_b, vector_index) as i32
                        + 255)
                        >> 8)
                        * time256)
                    >> 8) as u32
            };
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInter kernels.
pub(crate) fn flow_inter<T: Pixel>(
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
            let vx_f = (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8;
            let vy_f = (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8;
            let dst_f = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                vx_f,
                vy_f,
                pel,
            );
            let dst_f0 = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            );

            let vx_b = (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let vy_b = (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                vx_b,
                vy_b,
                pel,
            );
            let dst_b0 = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            );

            let mask_f = *get_dbg(mask_f, vector_index) as i32;
            let mask_b = *get_dbg(mask_b, vector_index) as i32;
            let mixed_f = (dst_f * (255 - mask_f)
                + ((mask_f * (dst_b * (255 - mask_b) + mask_b * dst_f0) + 255) >> 8)
                + 255)
                >> 8;
            let mixed_b = (dst_b * (255 - mask_b)
                + ((mask_b * (dst_f * (255 - mask_f) + mask_f * dst_b0) + 255) >> 8)
                + 255)
                >> 8;
            let value = ((mixed_f * (256 - time256) + mixed_b * time256) >> 8) as u32;
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInterExtra kernels.
pub(crate) fn flow_inter_extra<T: Pixel>(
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
                (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8,
                (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_ff = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_ff, vector_index) as i32 * time256) >> 8,
                (*get_dbg(vy_full_ff, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );
            let dst_bb = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                (*get_dbg(vy_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );

            let min_fb = min(dst_b, dst_f);
            let max_fb = max(dst_b, dst_f);
            let median_bb = max(min_fb, min(dst_bb, max_fb));
            let median_ff = max(min_fb, min(dst_ff, max_fb));
            let mask_f = *get_dbg(mask_f, vector_index) as i32;
            let mask_b = *get_dbg(mask_b, vector_index) as i32;
            let value = (((median_bb * mask_f + dst_f * (255 - mask_f) + 255) >> 8)
                * (256 - time256)
                + ((median_ff * mask_b + dst_b * (255 - mask_b) + 255) >> 8) * time256)
                >> 8;
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value as u32);
        }
    }
}
