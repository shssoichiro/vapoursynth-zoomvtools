#![allow(clippy::undocumented_unsafe_blocks)]
#![allow(unsafe_op_in_unsafe_fn)]

use std::{arch::x86_64::*, mem::size_of};

use crate::util::Pixel;
use zoomvtools::Subpel;

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn horizontal_offsets(pel_log: usize) -> __m256i {
    let pel = i32::try_from(pel_log).expect("pel log fits in i32");
    _mm256_set_epi32(
        7 << pel,
        6 << pel,
        5 << pel,
        4 << pel,
        3 << pel,
        2 << pel,
        1 << pel,
        0,
    )
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn gather_pixels_u8(row: *const u8, addresses: __m256i) -> __m256i {
    let gathered = _mm256_i32gather_epi32::<1>(row.cast(), addresses);
    _mm256_and_si256(gathered, _mm256_set1_epi32(0xff))
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn gather_pixels_u16(row: *const u16, addresses: __m256i) -> __m256i {
    let gathered = _mm256_i32gather_epi32::<2>(row.cast(), addresses);
    _mm256_and_si256(gathered, _mm256_set1_epi32(0xffff))
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn load_mask(mask: *const u8, x: usize) -> __m256i {
    _mm256_cvtepu8_epi32(_mm_loadl_epi64(mask.add(x).cast::<__m128i>()))
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn build_lookup_addresses_half(
    vx: *const i16,
    vy: *const i16,
    x: usize,
    stride: usize,
    pel_log: usize,
    hoffsets: __m256i,
) -> __m256i {
    let vx = _mm256_srai_epi32(_mm256_cvtepi16_epi32(_mm_loadu_si128(vx.add(x).cast())), 1);
    let vy = _mm256_srai_epi32(_mm256_cvtepi16_epi32(_mm_loadu_si128(vy.add(x).cast())), 1);

    let base_x = _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log);
    let x_offsets = _mm256_add_epi32(base_x, hoffsets);

    let stride_v = _mm256_set1_epi32(i32::try_from(stride).expect("stride fits in i32"));
    _mm256_add_epi32(
        _mm256_add_epi32(_mm256_mullo_epi32(vy, stride_v), vx),
        x_offsets,
    )
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn build_lookup_addresses_scaled(
    vx: *const i16,
    vy: *const i16,
    x: usize,
    time256: __m256i,
    stride: usize,
    pel_log: usize,
    hoffsets: __m256i,
) -> __m256i {
    let vx = _mm256_srai_epi32(
        _mm256_mullo_epi32(
            _mm256_cvtepi16_epi32(_mm_loadu_si128(vx.add(x).cast())),
            time256,
        ),
        8,
    );
    let vy = _mm256_srai_epi32(
        _mm256_mullo_epi32(
            _mm256_cvtepi16_epi32(_mm_loadu_si128(vy.add(x).cast())),
            time256,
        ),
        8,
    );

    let base_x = _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log);
    let x_offsets = _mm256_add_epi32(base_x, hoffsets);

    let stride_v = _mm256_set1_epi32(i32::try_from(stride).expect("stride fits in i32"));
    _mm256_add_epi32(
        _mm256_add_epi32(_mm256_mullo_epi32(vy, stride_v), vx),
        x_offsets,
    )
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn mul_shift8_u32_round256(lhs: __m256i, rhs: __m256i) -> __m256i {
    let qwords_256 = _mm256_set1_epi64x(256);

    let even = _mm256_srli_epi64(_mm256_add_epi64(_mm256_mul_epu32(lhs, rhs), qwords_256), 8);

    let lhs_hi = _mm256_srli_epi64(lhs, 32);
    let rhs_hi = _mm256_srli_epi64(rhs, 32);
    let odd = _mm256_srli_epi64(
        _mm256_add_epi64(_mm256_mul_epu32(lhs_hi, rhs_hi), qwords_256),
        8,
    );

    _mm256_or_si256(even, _mm256_slli_epi64(odd, 32))
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn store_8_u8(dst: *mut u8, values: __m256i) {
    let packed32 = _mm256_packus_epi32(values, values);
    let packed32 = _mm256_permute4x64_epi64(packed32, 0b11_10_10_00);
    let mut out = _mm256_castsi256_si128(packed32);
    out = _mm_packus_epi16(out, out);
    _mm_storel_epi64(dst.cast(), out);
}

#[inline]
#[target_feature(enable = "avx2")]
unsafe fn store_8_u16(dst: *mut u16, values: __m256i) {
    let packed32 = _mm256_packus_epi32(values, values);
    let packed32 = _mm256_permute4x64_epi64(packed32, 0b11_10_10_00);
    _mm_storeu_si128(dst.cast(), _mm256_castsi256_si128(packed32));
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_simple_u8(
    dst: &mut [u8],
    dst_stride: usize,
    backward: &[u8],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u8],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c255 = _mm256_set1_epi32(255);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out = if time256 == 128 {
                let dst_f = gather_pixels_u8(
                    forward_row,
                    build_lookup_addresses_half(
                        vx_f_row,
                        vy_f_row,
                        x,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u8(
                    backward_row,
                    build_lookup_addresses_half(
                        vx_b_row,
                        vy_b_row,
                        x,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let sum = _mm256_slli_epi32(_mm256_add_epi32(dst_f, dst_b), 8);
                let diff = _mm256_sub_epi32(dst_b, dst_f);
                let mask_diff = _mm256_sub_epi32(maskf, maskb);
                _mm256_srai_epi32(
                    _mm256_add_epi32(sum, _mm256_mullo_epi32(diff, mask_diff)),
                    9,
                )
            } else {
                let dst_f = gather_pixels_u8(
                    forward_row,
                    build_lookup_addresses_scaled(
                        vx_f_row,
                        vy_f_row,
                        x,
                        t,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u8(
                    backward_row,
                    build_lookup_addresses_scaled(
                        vx_b_row,
                        vy_b_row,
                        x,
                        t_inv,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let mix_f = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c255, maskf)),
                            _mm256_mullo_epi32(dst_b, maskf),
                        ),
                        c255,
                    ),
                    8,
                );
                let mix_b = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c255, maskb)),
                            _mm256_mullo_epi32(dst_f, maskb),
                        ),
                        c255,
                    ),
                    8,
                );

                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mix_f, t_inv),
                        _mm256_mullo_epi32(mix_b, t),
                    ),
                    8,
                )
            };

            store_8_u8(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let out = if time256 == 128 {
                let dst_f = gather_pixels_u8(
                    forward_row,
                    build_lookup_addresses_half(
                        vx_f_row,
                        vy_f_row,
                        x,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u8(
                    backward_row,
                    build_lookup_addresses_half(
                        vx_b_row,
                        vy_b_row,
                        x,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let sum = _mm256_slli_epi32(_mm256_add_epi32(dst_f, dst_b), 8);
                let diff = _mm256_sub_epi32(dst_b, dst_f);
                let mask_diff = _mm256_sub_epi32(maskf, maskb);
                _mm256_srai_epi32(
                    _mm256_add_epi32(sum, _mm256_mullo_epi32(diff, mask_diff)),
                    9,
                )
            } else {
                let dst_f = gather_pixels_u8(
                    forward_row,
                    build_lookup_addresses_scaled(
                        vx_f_row,
                        vy_f_row,
                        x,
                        t,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u8(
                    backward_row,
                    build_lookup_addresses_scaled(
                        vx_b_row,
                        vy_b_row,
                        x,
                        t_inv,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let mix_f = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c255, maskf)),
                            _mm256_mullo_epi32(dst_b, maskf),
                        ),
                        c255,
                    ),
                    8,
                );
                let mix_b = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c255, maskb)),
                            _mm256_mullo_epi32(dst_f, maskb),
                        ),
                        c255,
                    ),
                    8,
                );

                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mix_f, t_inv),
                        _mm256_mullo_epi32(mix_b, t),
                    ),
                    8,
                )
            };
            store_8_u8(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_simple_u16(
    dst: &mut [u16],
    dst_stride: usize,
    backward: &[u16],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u16],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c255 = _mm256_set1_epi32(255);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out = if time256 == 128 {
                let dst_f = gather_pixels_u16(
                    forward_row,
                    build_lookup_addresses_half(
                        vx_f_row,
                        vy_f_row,
                        x,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u16(
                    backward_row,
                    build_lookup_addresses_half(
                        vx_b_row,
                        vy_b_row,
                        x,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let sum = _mm256_slli_epi32(_mm256_add_epi32(dst_f, dst_b), 8);
                let diff = _mm256_sub_epi32(dst_b, dst_f);
                let mask_diff = _mm256_sub_epi32(maskf, maskb);
                _mm256_srai_epi32(
                    _mm256_add_epi32(sum, _mm256_mullo_epi32(diff, mask_diff)),
                    9,
                )
            } else {
                let dst_f = gather_pixels_u16(
                    forward_row,
                    build_lookup_addresses_scaled(
                        vx_f_row,
                        vy_f_row,
                        x,
                        t,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u16(
                    backward_row,
                    build_lookup_addresses_scaled(
                        vx_b_row,
                        vy_b_row,
                        x,
                        t_inv,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let mix_f = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c255, maskf)),
                            _mm256_mullo_epi32(dst_b, maskf),
                        ),
                        c255,
                    ),
                    8,
                );
                let mix_b = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c255, maskb)),
                            _mm256_mullo_epi32(dst_f, maskb),
                        ),
                        c255,
                    ),
                    8,
                );

                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mix_f, t_inv),
                        _mm256_mullo_epi32(mix_b, t),
                    ),
                    8,
                )
            };

            store_8_u16(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let out = if time256 == 128 {
                let dst_f = gather_pixels_u16(
                    forward_row,
                    build_lookup_addresses_half(
                        vx_f_row,
                        vy_f_row,
                        x,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u16(
                    backward_row,
                    build_lookup_addresses_half(
                        vx_b_row,
                        vy_b_row,
                        x,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let sum = _mm256_slli_epi32(_mm256_add_epi32(dst_f, dst_b), 8);
                let diff = _mm256_sub_epi32(dst_b, dst_f);
                let mask_diff = _mm256_sub_epi32(maskf, maskb);
                _mm256_srai_epi32(
                    _mm256_add_epi32(sum, _mm256_mullo_epi32(diff, mask_diff)),
                    9,
                )
            } else {
                let dst_f = gather_pixels_u16(
                    forward_row,
                    build_lookup_addresses_scaled(
                        vx_f_row,
                        vy_f_row,
                        x,
                        t,
                        forward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );
                let dst_b = gather_pixels_u16(
                    backward_row,
                    build_lookup_addresses_scaled(
                        vx_b_row,
                        vy_b_row,
                        x,
                        t_inv,
                        backward_stride,
                        pel_log,
                        hoffsets,
                    ),
                );

                let mix_f = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c255, maskf)),
                            _mm256_mullo_epi32(dst_b, maskf),
                        ),
                        c255,
                    ),
                    8,
                );
                let mix_b = _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_add_epi32(
                            _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c255, maskb)),
                            _mm256_mullo_epi32(dst_f, maskb),
                        ),
                        c255,
                    ),
                    8,
                );

                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mix_f, t_inv),
                        _mm256_mullo_epi32(mix_b, t),
                    ),
                    8,
                )
            };
            store_8_u16(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_u8(
    dst: &mut [u8],
    dst_stride: usize,
    backward: &[u8],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u8],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c256 = _mm256_set1_epi32(256);
    let c1 = _mm256_set1_epi32(1);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let dst_f = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let base_x = _mm256_add_epi32(
                _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log),
                hoffsets,
            );
            let dst_f0 = gather_pixels_u8(forward_row, base_x);
            let dst_b0 = gather_pixels_u8(backward_row, base_x);

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let maskf_inv = _mm256_sub_epi32(c256, maskf);
            let maskb_inv = _mm256_sub_epi32(c256, maskb);

            let dst_f_maskf_inv = _mm256_mullo_epi32(dst_f, maskf_inv);
            let dst_b_maskb_inv = _mm256_mullo_epi32(dst_b, maskb_inv);

            let f_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_b, maskb_inv),
                _mm256_mullo_epi32(dst_f0, maskb),
            );
            let b_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_f, maskf_inv),
                _mm256_mullo_epi32(dst_b0, maskf),
            );

            let f_inner = mul_shift8_u32_round256(f_base, maskf);
            let b_inner = mul_shift8_u32_round256(b_base, maskb);

            let mixed_f = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_f_maskf_inv, f_inner), c256),
                8,
            );
            let mixed_b = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_b_maskb_inv, b_inner), c256),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mixed_f, t_inv),
                        _mm256_mullo_epi32(mixed_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u8(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let dst_f = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let base_x = _mm256_add_epi32(
                _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log),
                hoffsets,
            );
            let dst_f0 = gather_pixels_u8(forward_row, base_x);
            let dst_b0 = gather_pixels_u8(backward_row, base_x);

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let maskf_inv = _mm256_sub_epi32(c256, maskf);
            let maskb_inv = _mm256_sub_epi32(c256, maskb);

            let dst_f_maskf_inv = _mm256_mullo_epi32(dst_f, maskf_inv);
            let dst_b_maskb_inv = _mm256_mullo_epi32(dst_b, maskb_inv);

            let f_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_b, maskb_inv),
                _mm256_mullo_epi32(dst_f0, maskb),
            );
            let b_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_f, maskf_inv),
                _mm256_mullo_epi32(dst_b0, maskf),
            );

            let f_inner = mul_shift8_u32_round256(f_base, maskf);
            let b_inner = mul_shift8_u32_round256(b_base, maskb);

            let mixed_f = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_f_maskf_inv, f_inner), c256),
                8,
            );
            let mixed_b = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_b_maskb_inv, b_inner), c256),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mixed_f, t_inv),
                        _mm256_mullo_epi32(mixed_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u8(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_u16(
    dst: &mut [u16],
    dst_stride: usize,
    backward: &[u16],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u16],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c256 = _mm256_set1_epi32(256);
    let c1 = _mm256_set1_epi32(1);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let dst_f = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let base_x = _mm256_add_epi32(
                _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log),
                hoffsets,
            );
            let dst_f0 = gather_pixels_u16(forward_row, base_x);
            let dst_b0 = gather_pixels_u16(backward_row, base_x);

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let maskf_inv = _mm256_sub_epi32(c256, maskf);
            let maskb_inv = _mm256_sub_epi32(c256, maskb);

            let dst_f_maskf_inv = _mm256_mullo_epi32(dst_f, maskf_inv);
            let dst_b_maskb_inv = _mm256_mullo_epi32(dst_b, maskb_inv);

            let f_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_b, maskb_inv),
                _mm256_mullo_epi32(dst_f0, maskb),
            );
            let b_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_f, maskf_inv),
                _mm256_mullo_epi32(dst_b0, maskf),
            );

            let f_inner = mul_shift8_u32_round256(f_base, maskf);
            let b_inner = mul_shift8_u32_round256(b_base, maskb);

            let mixed_f = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_f_maskf_inv, f_inner), c256),
                8,
            );
            let mixed_b = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_b_maskb_inv, b_inner), c256),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mixed_f, t_inv),
                        _mm256_mullo_epi32(mixed_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u16(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let dst_f = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let base_x = _mm256_add_epi32(
                _mm256_set1_epi32((i32::try_from(x).expect("x fits in i32")) << pel_log),
                hoffsets,
            );
            let dst_f0 = gather_pixels_u16(forward_row, base_x);
            let dst_b0 = gather_pixels_u16(backward_row, base_x);

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);
            let maskf_inv = _mm256_sub_epi32(c256, maskf);
            let maskb_inv = _mm256_sub_epi32(c256, maskb);

            let dst_f_maskf_inv = _mm256_mullo_epi32(dst_f, maskf_inv);
            let dst_b_maskb_inv = _mm256_mullo_epi32(dst_b, maskb_inv);

            let f_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_b, maskb_inv),
                _mm256_mullo_epi32(dst_f0, maskb),
            );
            let b_base = _mm256_add_epi32(
                _mm256_mullo_epi32(dst_f, maskf_inv),
                _mm256_mullo_epi32(dst_b0, maskf),
            );

            let f_inner = mul_shift8_u32_round256(f_base, maskf);
            let b_inner = mul_shift8_u32_round256(b_base, maskb);

            let mixed_f = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_f_maskf_inv, f_inner), c256),
                8,
            );
            let mixed_b = _mm256_srai_epi32(
                _mm256_add_epi32(_mm256_add_epi32(dst_b_maskb_inv, b_inner), c256),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(mixed_f, t_inv),
                        _mm256_mullo_epi32(mixed_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u16(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_extra_u8(
    dst: &mut [u8],
    dst_stride: usize,
    backward: &[u8],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u8],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c256 = _mm256_set1_epi32(256);
    let c1 = _mm256_set1_epi32(1);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let vx_bb_row = vx_full_bb.as_ptr().add(y * vector_pitch);
        let vx_ff_row = vx_full_ff.as_ptr().add(y * vector_pitch);
        let vy_bb_row = vy_full_bb.as_ptr().add(y * vector_pitch);
        let vy_ff_row = vy_full_ff.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let dst_f = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_ff = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_ff_row,
                    vy_ff_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_bb = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_bb_row,
                    vy_bb_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let min_fb = _mm256_min_epi32(dst_f, dst_b);
            let max_fb = _mm256_max_epi32(dst_f, dst_b);
            let median_bb = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_bb));
            let median_ff = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_ff));

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out_f = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_bb, maskf),
                        _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c256, maskf)),
                    ),
                    c256,
                ),
                8,
            );
            let out_b = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_ff, maskb),
                        _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c256, maskb)),
                    ),
                    c256,
                ),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(out_f, t_inv),
                        _mm256_mullo_epi32(out_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u8(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let dst_f = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_ff = gather_pixels_u8(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_ff_row,
                    vy_ff_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_bb = gather_pixels_u8(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_bb_row,
                    vy_bb_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let min_fb = _mm256_min_epi32(dst_f, dst_b);
            let max_fb = _mm256_max_epi32(dst_f, dst_b);
            let median_bb = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_bb));
            let median_ff = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_ff));

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out_f = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_bb, maskf),
                        _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c256, maskf)),
                    ),
                    c256,
                ),
                8,
            );
            let out_b = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_ff, maskb),
                        _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c256, maskb)),
                    ),
                    c256,
                ),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(out_f, t_inv),
                        _mm256_mullo_epi32(out_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u8(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
unsafe fn flow_inter_extra_u16(
    dst: &mut [u16],
    dst_stride: usize,
    backward: &[u16],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[u16],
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
    let pel_log = pel.log();
    let hoffsets = horizontal_offsets(pel_log);
    let width_avx2 = width & !7;
    let t = _mm256_set1_epi32(time256);
    let t_inv = _mm256_set1_epi32(256 - time256);
    let c256 = _mm256_set1_epi32(256);
    let c1 = _mm256_set1_epi32(1);

    for y in 0..height {
        let dst_row = dst.as_mut_ptr().add(y * dst_stride);
        let backward_row = backward
            .as_ptr()
            .offset(backward_origin_offset + (((y * backward_stride) << pel_log) as isize));
        let forward_row = forward
            .as_ptr()
            .offset(forward_origin_offset + (((y * forward_stride) << pel_log) as isize));

        let vx_b_row = vx_full_b.as_ptr().add(y * vector_pitch);
        let vx_f_row = vx_full_f.as_ptr().add(y * vector_pitch);
        let vy_b_row = vy_full_b.as_ptr().add(y * vector_pitch);
        let vy_f_row = vy_full_f.as_ptr().add(y * vector_pitch);
        let vx_bb_row = vx_full_bb.as_ptr().add(y * vector_pitch);
        let vx_ff_row = vx_full_ff.as_ptr().add(y * vector_pitch);
        let vy_bb_row = vy_full_bb.as_ptr().add(y * vector_pitch);
        let vy_ff_row = vy_full_ff.as_ptr().add(y * vector_pitch);
        let mask_b_row = mask_b.as_ptr().add(y * vector_pitch);
        let mask_f_row = mask_f.as_ptr().add(y * vector_pitch);

        for x in (0..width_avx2).step_by(8) {
            let dst_f = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_ff = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_ff_row,
                    vy_ff_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_bb = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_bb_row,
                    vy_bb_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let min_fb = _mm256_min_epi32(dst_f, dst_b);
            let max_fb = _mm256_max_epi32(dst_f, dst_b);
            let median_bb = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_bb));
            let median_ff = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_ff));

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out_f = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_bb, maskf),
                        _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c256, maskf)),
                    ),
                    c256,
                ),
                8,
            );
            let out_b = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_ff, maskb),
                        _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c256, maskb)),
                    ),
                    c256,
                ),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(out_f, t_inv),
                        _mm256_mullo_epi32(out_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u16(dst_row.add(x), out);
        }

        if width_avx2 < width {
            let x = width - 8;
            let dst_f = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_f_row,
                    vy_f_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_b = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_b_row,
                    vy_b_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_ff = gather_pixels_u16(
                forward_row,
                build_lookup_addresses_scaled(
                    vx_ff_row,
                    vy_ff_row,
                    x,
                    t,
                    forward_stride,
                    pel_log,
                    hoffsets,
                ),
            );
            let dst_bb = gather_pixels_u16(
                backward_row,
                build_lookup_addresses_scaled(
                    vx_bb_row,
                    vy_bb_row,
                    x,
                    t_inv,
                    backward_stride,
                    pel_log,
                    hoffsets,
                ),
            );

            let min_fb = _mm256_min_epi32(dst_f, dst_b);
            let max_fb = _mm256_max_epi32(dst_f, dst_b);
            let median_bb = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_bb));
            let median_ff = _mm256_max_epi32(min_fb, _mm256_min_epi32(max_fb, dst_ff));

            let maskf = load_mask(mask_f_row, x);
            let maskb = load_mask(mask_b_row, x);

            let out_f = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_bb, maskf),
                        _mm256_mullo_epi32(dst_f, _mm256_sub_epi32(c256, maskf)),
                    ),
                    c256,
                ),
                8,
            );
            let out_b = _mm256_srai_epi32(
                _mm256_add_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(median_ff, maskb),
                        _mm256_mullo_epi32(dst_b, _mm256_sub_epi32(c256, maskb)),
                    ),
                    c256,
                ),
                8,
            );

            let out = _mm256_sub_epi32(
                _mm256_srai_epi32(
                    _mm256_add_epi32(
                        _mm256_mullo_epi32(out_f, t_inv),
                        _mm256_mullo_epi32(out_b, t),
                    ),
                    8,
                ),
                c1,
            );
            store_8_u16(dst_row.add(x), out);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
pub(super) unsafe fn flow_inter_simple<T: Pixel>(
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
    match size_of::<T>() {
        1 => flow_inter_simple_u8(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        2 => flow_inter_simple_u16(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        _ => unreachable!(),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
pub(super) unsafe fn flow_inter<T: Pixel>(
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
    match size_of::<T>() {
        1 => flow_inter_u8(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        2 => flow_inter_u16(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        _ => unreachable!(),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows scalar path"
)]
#[target_feature(enable = "avx2")]
pub(super) unsafe fn flow_inter_extra<T: Pixel>(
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
    match size_of::<T>() {
        1 => flow_inter_extra_u8(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        2 => flow_inter_extra_u16(
            std::slice::from_raw_parts_mut(dst.as_mut_ptr().cast(), dst.len()),
            dst_stride,
            std::slice::from_raw_parts(backward.as_ptr().cast(), backward.len()),
            backward_stride,
            backward_origin_offset,
            std::slice::from_raw_parts(forward.as_ptr().cast(), forward.len()),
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
        ),
        _ => unreachable!(),
    }
}
