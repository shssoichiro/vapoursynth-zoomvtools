#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::undocumented_unsafe_blocks, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

use crate::params::Subpel;

use super::{flow_inter, flow_inter_extra, flow_inter_simple};

#[allow(dead_code)]
fn make_plane_u8(_width: usize, height: usize, stride: usize, pel: Subpel) -> (Vec<u8>, isize) {
    let pel_log = pel.log();
    let scaled_stride = stride << pel_log;
    let scaled_height = height << pel_log;
    let pad = 96usize;
    let total_height = scaled_height + pad * 2;
    let mut plane = vec![0u8; scaled_stride * total_height + pad * 2];

    for y in 0..total_height {
        for x in 0..scaled_stride {
            let index = y * scaled_stride + x;
            plane[index] = ((x * 17 + y * 13 + (x * y) % 29 + 31) & 0xff) as u8;
        }
    }

    let origin_offset = (pad * scaled_stride + pad) as isize;
    (plane, origin_offset)
}

#[allow(dead_code)]
fn make_plane_u16(_width: usize, height: usize, stride: usize, pel: Subpel) -> (Vec<u16>, isize) {
    let pel_log = pel.log();
    let scaled_stride = stride << pel_log;
    let scaled_height = height << pel_log;
    let pad = 96usize;
    let total_height = scaled_height + pad * 2;
    let mut plane = vec![0u16; scaled_stride * total_height + pad * 2];

    for y in 0..total_height {
        for x in 0..scaled_stride {
            let index = y * scaled_stride + x;
            plane[index] = ((x * 101 + y * 37 + (x * y) % 61 + 1023) & 0xffff) as u16;
        }
    }

    let origin_offset = (pad * scaled_stride + pad) as isize;
    (plane, origin_offset)
}

#[allow(clippy::type_complexity, reason = "test fixture")]
#[allow(dead_code)]
fn make_vectors_masks(
    width: usize,
    height: usize,
    vector_pitch: usize,
) -> (
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<u8>,
    Vec<u8>,
) {
    let len = vector_pitch * height;
    let mut vx_b = vec![0i16; len];
    let mut vx_f = vec![0i16; len];
    let mut vy_b = vec![0i16; len];
    let mut vy_f = vec![0i16; len];
    let mut vx_bb = vec![0i16; len];
    let mut vx_ff = vec![0i16; len];
    let mut vy_bb = vec![0i16; len];
    let mut vy_ff = vec![0i16; len];
    let mut mask_b = vec![0u8; len];
    let mut mask_f = vec![0u8; len];

    for y in 0..height {
        for x in 0..width {
            let index = y * vector_pitch + x;
            vx_b[index] = ((x * 5 + y * 3) % 15) as i16 - 7;
            vy_b[index] = ((x * 3 + y * 7) % 13) as i16 - 6;
            vx_f[index] = ((x * 7 + y * 2) % 17) as i16 - 8;
            vy_f[index] = ((x * 2 + y * 5) % 11) as i16 - 5;
            vx_bb[index] = ((x * 4 + y * 9) % 13) as i16 - 6;
            vy_bb[index] = ((x * 6 + y * 4) % 15) as i16 - 7;
            vx_ff[index] = ((x * 9 + y * 6) % 19) as i16 - 9;
            vy_ff[index] = ((x * 5 + y * 8) % 17) as i16 - 8;
            mask_b[index] = ((x * 31 + y * 17 + 47) & 0xff) as u8;
            mask_f[index] = ((x * 19 + y * 29 + 73) & 0xff) as u8;
        }
    }

    (
        vx_b, vx_f, vy_b, vy_f, vx_bb, vx_ff, vy_bb, vy_ff, mask_b, mask_f,
    )
}

#[test]
fn flow_inter_zero_vectors_blends_current_and_future_samples() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let vx_b = vec![0i16];
    let vy_b = vec![0i16];
    let vx_f = vec![0i16];
    let vy_f = vec![0i16];
    let mask_b = vec![0u8];
    let mask_f = vec![0u8];

    flow_inter(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &vx_b,
        &vx_f,
        &vy_b,
        &vy_f,
        &mask_b,
        &mask_f,
        1,
        1,
        1,
        128,
        Subpel::Full,
    );

    assert_eq!(dst, vec![15]);
}

#[test]
fn flow_inter_matches_c_rounding_for_nested_mask_mix() {
    let mut dst = vec![99u8; 1];
    let pref_b = vec![2u8, 0];
    let pref_f = vec![0u8, 0];
    let vx_b = vec![3i16];
    let vy_b = vec![0i16];
    let vx_f = vec![0i16];
    let vy_f = vec![0i16];
    let mask_b = vec![200u8];
    let mask_f = vec![200u8];

    flow_inter(
        &mut dst,
        1,
        &pref_b,
        2,
        0,
        &pref_f,
        2,
        0,
        &vx_b,
        &vx_f,
        &vy_b,
        &vy_f,
        &mask_b,
        &mask_f,
        1,
        1,
        1,
        129,
        Subpel::Full,
    );

    assert_eq!(dst, vec![0]);
}

#[test]
fn flow_inter_simple_midpoint_matches_flat_average() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let zero_v = vec![0i16];
    let zero_mask = vec![0u8];

    flow_inter_simple(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_mask,
        &zero_mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
    );

    assert_eq!(dst, vec![15]);
}

#[test]
fn flow_inter_extra_zero_vectors_matches_regular_midpoint_for_flat_inputs() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let zero_v = vec![0i16];
    let zero_mask = vec![0u8];

    flow_inter_extra(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_mask,
        &zero_mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
    );

    assert_eq!(dst, vec![15]);
}

#[test]
fn flow_inter_extra_matches_c_rounding_for_low_weight_case() {
    let mut dst = vec![99u8; 1];
    let pref_b = vec![1u8];
    let pref_f = vec![0u8];
    let zero_v = vec![0i16];
    let mask_b = vec![0u8];
    let mask_f = vec![1u8];

    flow_inter_extra(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
        &mask_b,
        &mask_f,
        1,
        1,
        1,
        1,
        Subpel::Full,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
    );

    assert_eq!(dst, vec![0]);
}

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
#[test]
fn flow_inter_simple_avx2_matches_rust_u8_and_u16() {
    if !should_run("avx2") {
        return;
    }

    for &pel in &[Subpel::Full, Subpel::Half, Subpel::Quarter] {
        for &(width, height, stride, vector_pitch, time256) in
            &[(24, 9, 41, 37, 128), (19, 8, 35, 27, 173)]
        {
            let (backward_u8, backward_origin) = make_plane_u8(width, height, stride, pel);
            let (forward_u8, forward_origin) = make_plane_u8(width, height, stride + 1, pel);
            let (backward_u16, _) = make_plane_u16(width, height, stride, pel);
            let (forward_u16, _) = make_plane_u16(width, height, stride + 1, pel);
            let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
                make_vectors_masks(width, height, vector_pitch);

            let mut rust_u8 = vec![0u8; (width + 13) * height];
            let mut simd_u8 = vec![0u8; (width + 13) * height];
            let mut rust_u16 = vec![0u16; (width + 11) * height];
            let mut simd_u16 = vec![0u16; (width + 11) * height];

            super::flow_inter_simple_rust(
                &mut rust_u8,
                width + 13,
                &backward_u8,
                stride,
                backward_origin,
                &forward_u8,
                stride + 1,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
            unsafe {
                super::avx2::flow_inter_simple(
                    &mut simd_u8,
                    width + 13,
                    &backward_u8,
                    stride,
                    backward_origin,
                    &forward_u8,
                    stride + 1,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                );
            }
            assert_eq!(simd_u8, rust_u8);

            super::flow_inter_simple_rust(
                &mut rust_u16,
                width + 11,
                &backward_u16,
                stride,
                backward_origin,
                &forward_u16,
                stride + 1,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
            unsafe {
                super::avx2::flow_inter_simple(
                    &mut simd_u16,
                    width + 11,
                    &backward_u16,
                    stride,
                    backward_origin,
                    &forward_u16,
                    stride + 1,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                );
            }
            assert_eq!(simd_u16, rust_u16);
        }
    }
}

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
#[test]
fn flow_inter_avx2_matches_rust_u8_and_u16() {
    if !should_run("avx2") {
        return;
    }

    for &pel in &[Subpel::Full, Subpel::Half, Subpel::Quarter] {
        for &(width, height, stride, vector_pitch, time256) in
            &[(23, 10, 37, 29, 96), (18, 9, 33, 25, 201)]
        {
            let (backward_u8, backward_origin) = make_plane_u8(width, height, stride, pel);
            let (forward_u8, forward_origin) = make_plane_u8(width, height, stride + 2, pel);
            let (backward_u16, _) = make_plane_u16(width, height, stride, pel);
            let (forward_u16, _) = make_plane_u16(width, height, stride + 2, pel);
            let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
                make_vectors_masks(width, height, vector_pitch);

            let mut rust_u8 = vec![0u8; (width + 9) * height];
            let mut simd_u8 = vec![0u8; (width + 9) * height];
            let mut rust_u16 = vec![0u16; (width + 7) * height];
            let mut simd_u16 = vec![0u16; (width + 7) * height];

            super::flow_inter_rust(
                &mut rust_u8,
                width + 9,
                &backward_u8,
                stride,
                backward_origin,
                &forward_u8,
                stride + 2,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
            unsafe {
                super::avx2::flow_inter(
                    &mut simd_u8,
                    width + 9,
                    &backward_u8,
                    stride,
                    backward_origin,
                    &forward_u8,
                    stride + 2,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                );
            }
            assert_eq!(simd_u8, rust_u8);

            super::flow_inter_rust(
                &mut rust_u16,
                width + 7,
                &backward_u16,
                stride,
                backward_origin,
                &forward_u16,
                stride + 2,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
            );
            unsafe {
                super::avx2::flow_inter(
                    &mut simd_u16,
                    width + 7,
                    &backward_u16,
                    stride,
                    backward_origin,
                    &forward_u16,
                    stride + 2,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                );
            }
            assert_eq!(simd_u16, rust_u16);
        }
    }
}

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
#[test]
fn flow_inter_extra_avx2_matches_rust_u8_and_u16() {
    if !should_run("avx2") {
        return;
    }

    for &pel in &[Subpel::Full, Subpel::Half, Subpel::Quarter] {
        for &(width, height, stride, vector_pitch, time256) in
            &[(21, 9, 39, 31, 64), (17, 8, 34, 23, 191)]
        {
            let (backward_u8, backward_origin) = make_plane_u8(width, height, stride, pel);
            let (forward_u8, forward_origin) = make_plane_u8(width, height, stride + 3, pel);
            let (backward_u16, _) = make_plane_u16(width, height, stride, pel);
            let (forward_u16, _) = make_plane_u16(width, height, stride + 3, pel);
            let (vx_b, vx_f, vy_b, vy_f, vx_bb, vx_ff, vy_bb, vy_ff, mask_b, mask_f) =
                make_vectors_masks(width, height, vector_pitch);

            let mut rust_u8 = vec![0u8; (width + 5) * height];
            let mut simd_u8 = vec![0u8; (width + 5) * height];
            let mut rust_u16 = vec![0u16; (width + 3) * height];
            let mut simd_u16 = vec![0u16; (width + 3) * height];

            super::flow_inter_extra_rust(
                &mut rust_u8,
                width + 5,
                &backward_u8,
                stride,
                backward_origin,
                &forward_u8,
                stride + 3,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
                &vx_bb,
                &vx_ff,
                &vy_bb,
                &vy_ff,
            );
            unsafe {
                super::avx2::flow_inter_extra(
                    &mut simd_u8,
                    width + 5,
                    &backward_u8,
                    stride,
                    backward_origin,
                    &forward_u8,
                    stride + 3,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                    &vx_bb,
                    &vx_ff,
                    &vy_bb,
                    &vy_ff,
                );
            }
            assert_eq!(simd_u8, rust_u8);

            super::flow_inter_extra_rust(
                &mut rust_u16,
                width + 3,
                &backward_u16,
                stride,
                backward_origin,
                &forward_u16,
                stride + 3,
                forward_origin,
                &vx_b,
                &vx_f,
                &vy_b,
                &vy_f,
                &mask_b,
                &mask_f,
                vector_pitch,
                width,
                height,
                time256,
                pel,
                &vx_bb,
                &vx_ff,
                &vy_bb,
                &vy_ff,
            );
            unsafe {
                super::avx2::flow_inter_extra(
                    &mut simd_u16,
                    width + 3,
                    &backward_u16,
                    stride,
                    backward_origin,
                    &forward_u16,
                    stride + 3,
                    forward_origin,
                    &vx_b,
                    &vx_f,
                    &vy_b,
                    &vy_f,
                    &mask_b,
                    &mask_f,
                    vector_pitch,
                    width,
                    height,
                    time256,
                    pel,
                    &vx_bb,
                    &vx_ff,
                    &vy_bb,
                    &vy_ff,
                );
            }
            assert_eq!(simd_u16, rust_u16);
        }
    }
}
