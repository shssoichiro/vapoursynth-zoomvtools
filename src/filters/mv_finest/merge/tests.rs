#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::undocumented_unsafe_blocks, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

use std::num::{NonZeroU8, NonZeroUsize};

use pastey::paste;

use crate::{mv_plane::MVPlane, params::Subpel, tests::should_run};

fn make_test_plane(pel: Subpel, width: usize, height: usize) -> MVPlane {
    make_test_plane_with_pitch(pel, width, height, width)
}

fn make_test_plane_with_pitch(pel: Subpel, width: usize, height: usize, pitch: usize) -> MVPlane {
    MVPlane::new(
        NonZeroUsize::new(width).unwrap(),
        NonZeroUsize::new(height).unwrap(),
        pel,
        0,
        0,
        NonZeroU8::new(8).unwrap(),
        0,
        NonZeroUsize::new(pitch).unwrap(),
    )
    .unwrap()
}

fn make_patterned_src_u8(plane_count: usize, width: usize, height: usize) -> Vec<u8> {
    (0..plane_count)
        .flat_map(|plane_idx| {
            (0..height).flat_map(move |y| {
                (0..width).map(move |x| ((plane_idx * 29 + y * 11 + x * 3) % 251) as u8)
            })
        })
        .collect()
}

fn make_patterned_src_u16(plane_count: usize, width: usize, height: usize) -> Vec<u16> {
    (0..plane_count)
        .flat_map(|plane_idx| {
            (0..height).flat_map(move |y| {
                (0..width)
                    .map(move |x| 1000u16 + plane_idx as u16 * 257 + y as u16 * 19 + x as u16 * 5)
            })
        })
        .collect()
}

fn expected_merge_without_padding<T: Copy, const PEL: usize>(
    src: &[T],
    width: usize,
    height: usize,
) -> Vec<T> {
    let plane_area = width * height;
    let mut dst = Vec::with_capacity(plane_area * PEL * PEL);

    for y in 0..height {
        for sub_y in 0..PEL {
            for x in 0..width {
                for sub_x in 0..PEL {
                    let plane_idx = sub_x | (sub_y * PEL);
                    let src_idx = plane_idx * plane_area + y * width + x;
                    dst.push(src[src_idx]);
                }
            }
        }
    }

    dst
}

macro_rules! create_tests {
    ($module:ident) => {
        paste! {
            #[test]
            fn [<test_merge_4_planes_to_big_u8_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane(Subpel::Half, 2, 2);
                let src = vec![
                    0u8, 1, 2, 3,
                    10, 11, 12, 13,
                    20, 21, 22, 23,
                    30, 31, 32, 33,
                ];
                let mut dst = vec![255u8; 16];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(
                    dst,
                    vec![0, 10, 1, 11, 20, 30, 21, 31, 2, 12, 3, 13, 22, 32, 23, 33,]
                );
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u16_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane(Subpel::Half, 1, 2);
                let src = vec![100u16, 101, 200, 201, 300, 301, 400, 401];
                let mut dst = vec![0u16; 8];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(2).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, vec![100, 200, 300, 400, 101, 201, 301, 401]);
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane(Subpel::Quarter, 1, 1);
                let src = (0u8..16).collect::<Vec<_>>();
                let mut dst = vec![255u8; 16];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, (0u8..16).collect::<Vec<_>>());
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane(Subpel::Quarter, 1, 1);
                let src = (100u16..116).collect::<Vec<_>>();
                let mut dst = vec![0u16; 16];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, (100u16..116).collect::<Vec<_>>());
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u8_with_padding_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane_with_pitch(Subpel::Half, 2, 1, 4);
                let src = vec![
                    1u8, 2, 250, 251,
                    11, 12, 252, 253,
                    21, 22, 254, 255,
                    31, 32, 240, 241,
                ];
                let mut dst = vec![99u8; 12];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(6).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, vec![1, 11, 2, 12, 99, 99, 21, 31, 22, 32, 99, 99]);
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u16_with_padding_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane_with_pitch(Subpel::Half, 2, 1, 4);
                let src = vec![
                    100u16, 101, 65000, 65001,
                    200, 201, 65002, 65003,
                    300, 301, 65004, 65005,
                    400, 401, 65006, 65007,
                ];
                let mut dst = vec![999u16; 12];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(6).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, vec![100, 200, 101, 201, 999, 999, 300, 400, 301, 401, 999, 999]);
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u8_vector_and_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 37;
                let height = 2;
                let plane = make_test_plane(Subpel::Half, width, height);
                let src = make_patterned_src_u8(4, width, height);
                let mut dst = vec![255u8; width * 2 * height * 2];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 2).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 2>(&src, width, height));
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u8_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 16;
                let height = 2;
                let plane = make_test_plane(Subpel::Half, width, height);
                let src = make_patterned_src_u8(4, width, height);
                let mut dst = vec![255u8; width * 2 * height * 2];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 2).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 2>(&src, width, height));
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u16_vector_and_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 21;
                let height = 2;
                let plane = make_test_plane(Subpel::Half, width, height);
                let src = make_patterned_src_u16(4, width, height);
                let mut dst = vec![0u16; width * 2 * height * 2];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 2).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 2>(&src, width, height));
            }

            #[test]
            fn [<test_merge_4_planes_to_big_u16_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 8;
                let height = 2;
                let plane = make_test_plane(Subpel::Half, width, height);
                let src = make_patterned_src_u16(4, width, height);
                let mut dst = vec![0u16; width * 2 * height * 2];

                verify_asm!($module, merge_4_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 2).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 2>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_vector_and_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 37;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u8(16, width, height);
                let mut dst = vec![255u8; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_vector_and_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 48;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u8(16, width, height);
                let mut dst = vec![255u8; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 16;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u8(16, width, height);
                let mut dst = vec![255u8; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_with_padding_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane_with_pitch(Subpel::Quarter, 2, 1, 4);
                let src = vec![
                    1u8, 2, 200, 201,
                    11, 12, 202, 203,
                    21, 22, 204, 205,
                    31, 32, 206, 207,
                    41, 42, 208, 209,
                    51, 52, 210, 211,
                    61, 62, 212, 213,
                    71, 72, 214, 215,
                    81, 82, 216, 217,
                    91, 92, 218, 219,
                    101, 102, 220, 221,
                    111, 112, 222, 223,
                    121, 122, 224, 225,
                    131, 132, 226, 227,
                    141, 142, 228, 229,
                    151, 152, 230, 231,
                ];
                let mut dst = vec![99u8; 40];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(10).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(
                    dst,
                    vec![
                        1, 11, 21, 31, 2, 12, 22, 32, 99, 99,
                        41, 51, 61, 71, 42, 52, 62, 72, 99, 99,
                        81, 91, 101, 111, 82, 92, 102, 112, 99, 99,
                        121, 131, 141, 151, 122, 132, 142, 152, 99, 99,
                    ]
                );
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u8_wide_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 17;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u8(16, width, height);
                let mut dst = vec![255u8; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u8, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 8;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u16(16, width, height);
                let mut dst = vec![0u16; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_vector_and_half_simd_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 24;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u16(16, width, height);
                let mut dst = vec![0u16; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_half_simd_and_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 9;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u16(16, width, height);
                let mut dst = vec![0u16; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 4>(&src, width, height));
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_with_padding_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let plane = make_test_plane_with_pitch(Subpel::Quarter, 2, 1, 4);
                let src = vec![
                    100u16, 101, 65000, 65001,
                    200, 201, 65002, 65003,
                    300, 301, 65004, 65005,
                    400, 401, 65006, 65007,
                    500, 501, 65008, 65009,
                    600, 601, 65010, 65011,
                    700, 701, 65012, 65013,
                    800, 801, 65014, 65015,
                    900, 901, 65016, 65017,
                    1000, 1001, 65018, 65019,
                    1100, 1101, 65020, 65021,
                    1200, 1201, 65022, 65023,
                    1300, 1301, 65024, 65025,
                    1400, 1401, 65026, 65027,
                    1500, 1501, 65028, 65029,
                    1600, 1601, 65030, 65031,
                ];
                let mut dst = vec![999u16; 40];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(10).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(
                    dst,
                    vec![
                        100, 200, 300, 400, 101, 201, 301, 401, 999, 999,
                        500, 600, 700, 800, 501, 601, 701, 801, 999, 999,
                        900, 1000, 1100, 1200, 901, 1001, 1101, 1201, 999, 999,
                        1300, 1400, 1500, 1600, 1301, 1401, 1501, 1601, 999, 999,
                    ]
                );
            }

            #[test]
            fn [<test_merge_16_planes_to_big_u16_wide_tail_ $module>]() {
                if !should_run(stringify!($module)) {
                    return;
                }

                let width = 17;
                let height = 2;
                let plane = make_test_plane(Subpel::Quarter, width, height);
                let src = make_patterned_src_u16(16, width, height);
                let mut dst = vec![0u16; width * 4 * height * 4];

                verify_asm!($module, merge_16_planes_to_big(
                    &mut dst,
                    NonZeroUsize::new(width * 4).unwrap(),
                    &src,
                    &plane,
                ));

                assert_eq!(dst, expected_merge_without_padding::<u16, 4>(&src, width, height));
            }
        }
    };
}

create_tests!(rust);

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
create_tests!(avx2);
