#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::undocumented_unsafe_blocks, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
use std::mem::size_of;
use std::num::{NonZeroU8, NonZeroUsize};

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
const OVERLAP_SIZES: &[(usize, usize)] = &[
    (2, 2),
    (2, 4),
    (4, 2),
    (4, 4),
    (4, 8),
    (8, 1),
    (8, 2),
    (8, 4),
    (8, 8),
    (8, 16),
    (16, 1),
    (16, 2),
    (16, 4),
    (16, 8),
    (16, 16),
    (16, 32),
    (32, 8),
    (32, 16),
    (32, 32),
    (32, 64),
    (64, 16),
    (64, 32),
    (64, 64),
    (64, 128),
    (128, 32),
    (128, 64),
    (128, 128),
];

fn nz(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).expect("test value must be non-zero")
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
fn build_u8_src(width: usize, height: usize, stride: usize) -> Vec<u8> {
    let mut src = vec![0_u8; stride * height];
    for y in 0..height {
        for x in 0..width {
            src[y * stride + x] = ((y * 37 + x * 11 + 5) & 0xff) as u8;
        }
    }
    src
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
fn build_u16_src(width: usize, height: usize, stride: usize) -> Vec<u16> {
    let mut src = vec![0_u16; stride * height];
    for y in 0..height {
        for x in 0..width {
            src[y * stride + x] = ((y * 541 + x * 173 + 19) % 65_535) as u16;
        }
    }
    src
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
fn build_window(width: usize, height: usize, stride: usize) -> Vec<u16> {
    let mut window = vec![0_u16; stride * height];
    for y in 0..height {
        for x in 0..width {
            window[y * stride + x] = ((y * 97 + x * 53 + 31) % 2_049) as u16;
        }
    }
    window
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
macro_rules! dispatch_overlaps_u8 {
    (
        $module:ident,
        $width:expr,
        $height:expr,
        $dest:expr,
        $dest_stride_bytes:expr,
        $src:expr,
        $src_stride_bytes:expr,
        $window:expr,
        $window_stride:expr
    ) => {
        match ($width, $height) {
            (2, 2) => unsafe {
                $module::<2, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (2, 4) => unsafe {
                $module::<2, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 2) => unsafe {
                $module::<4, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 4) => unsafe {
                $module::<4, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 8) => unsafe {
                $module::<4, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 1) => unsafe {
                $module::<8, 1>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 2) => unsafe {
                $module::<8, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 4) => unsafe {
                $module::<8, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 8) => unsafe {
                $module::<8, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 16) => unsafe {
                $module::<8, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 1) => unsafe {
                $module::<16, 1>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 2) => unsafe {
                $module::<16, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 4) => unsafe {
                $module::<16, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 8) => unsafe {
                $module::<16, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 16) => unsafe {
                $module::<16, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 32) => unsafe {
                $module::<16, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 8) => unsafe {
                $module::<32, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 16) => unsafe {
                $module::<32, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 32) => unsafe {
                $module::<32, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 64) => unsafe {
                $module::<32, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 16) => unsafe {
                $module::<64, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 32) => unsafe {
                $module::<64, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 64) => unsafe {
                $module::<64, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 128) => unsafe {
                $module::<64, 128>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 32) => unsafe {
                $module::<128, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 64) => unsafe {
                $module::<128, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 128) => unsafe {
                $module::<128, 128>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            _ => unreachable!("unsupported overlap block size"),
        }
    };
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
macro_rules! dispatch_overlaps_u16 {
    (
        $module:ident,
        $width:expr,
        $height:expr,
        $dest:expr,
        $dest_stride_bytes:expr,
        $src:expr,
        $src_stride_bytes:expr,
        $window:expr,
        $window_stride:expr
    ) => {
        match ($width, $height) {
            (2, 2) => unsafe {
                $module::<2, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (2, 4) => unsafe {
                $module::<2, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 2) => unsafe {
                $module::<4, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 4) => unsafe {
                $module::<4, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (4, 8) => unsafe {
                $module::<4, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 1) => unsafe {
                $module::<8, 1>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 2) => unsafe {
                $module::<8, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 4) => unsafe {
                $module::<8, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 8) => unsafe {
                $module::<8, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (8, 16) => unsafe {
                $module::<8, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 1) => unsafe {
                $module::<16, 1>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 2) => unsafe {
                $module::<16, 2>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 4) => unsafe {
                $module::<16, 4>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 8) => unsafe {
                $module::<16, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 16) => unsafe {
                $module::<16, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (16, 32) => unsafe {
                $module::<16, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 8) => unsafe {
                $module::<32, 8>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 16) => unsafe {
                $module::<32, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 32) => unsafe {
                $module::<32, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (32, 64) => unsafe {
                $module::<32, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 16) => unsafe {
                $module::<64, 16>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 32) => unsafe {
                $module::<64, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 64) => unsafe {
                $module::<64, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (64, 128) => unsafe {
                $module::<64, 128>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 32) => unsafe {
                $module::<128, 32>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 64) => unsafe {
                $module::<128, 64>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            (128, 128) => unsafe {
                $module::<128, 128>(
                    $dest,
                    $dest_stride_bytes,
                    $src,
                    $src_stride_bytes,
                    $window,
                    $window_stride,
                )
            },
            _ => unreachable!("unsupported overlap block size"),
        }
    };
}

#[test]
fn overlaps_u8_uses_byte_strides() {
    let mut dest = [0_u16; 8];
    let mut src = [0_u8; 8];
    src[0] = 10;
    src[1] = 20;
    src[4] = 30;
    src[5] = 40;
    let window = [64_u16; 8];

    unsafe {
        super::rust::overlaps_u8::<2, 2>(
            dest.as_mut_ptr().cast(),
            nz(8),
            src.as_ptr(),
            nz(4),
            window.as_ptr(),
            nz(4),
        );
    }

    assert_eq!(dest[0], 10);
    assert_eq!(dest[1], 20);
    assert_eq!(dest[4], 30);
    assert_eq!(dest[5], 40);
}

#[test]
fn overlaps_u16_uses_byte_strides() {
    let mut dest = [0_u32; 8];
    let mut src = [0_u16; 8];
    src[0] = 100;
    src[1] = 200;
    src[4] = 300;
    src[5] = 400;
    let window = [64_u16; 8];

    unsafe {
        super::rust::overlaps_u16::<2, 2>(
            dest.as_mut_ptr().cast(),
            nz(16),
            src.as_ptr().cast(),
            nz(8),
            window.as_ptr(),
            nz(4),
        );
    }

    assert_eq!(dest[0], 100);
    assert_eq!(dest[1], 200);
    assert_eq!(dest[4], 300);
    assert_eq!(dest[5], 400);
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
#[test]
fn overlaps_u8_avx2_matches_rust_all_sizes() {
    use super::{avx2::overlaps_u8 as avx2_overlaps_u8, rust::overlaps_u8 as rust_overlaps_u8};

    for &(w, h) in OVERLAP_SIZES {
        let src_stride = w + 5;
        let dest_stride = w + 3;
        let window_stride = w + 7;
        let src = build_u8_src(w, h, src_stride);
        let window = build_window(w, h, window_stride);

        let mut rust_dest = vec![0_u16; dest_stride * h];
        for (i, value) in rust_dest.iter_mut().enumerate() {
            *value = ((i * 17 + 3) & 0x1fff) as u16;
        }
        let mut avx_dest = rust_dest.clone();

        dispatch_overlaps_u8!(
            rust_overlaps_u8,
            w,
            h,
            rust_dest.as_mut_ptr().cast(),
            nz(dest_stride * size_of::<u16>()),
            src.as_ptr(),
            nz(src_stride),
            window.as_ptr(),
            nz(window_stride)
        );
        dispatch_overlaps_u8!(
            avx2_overlaps_u8,
            w,
            h,
            avx_dest.as_mut_ptr().cast(),
            nz(dest_stride * size_of::<u16>()),
            src.as_ptr(),
            nz(src_stride),
            window.as_ptr(),
            nz(window_stride)
        );

        assert_eq!(avx_dest, rust_dest, "failed at {w}x{h}");
    }
}

#[cfg(all(target_arch = "x86_64", not(feature = "no_simd")))]
#[test]
fn overlaps_u16_avx2_matches_rust_all_sizes() {
    use super::{avx2::overlaps_u16 as avx2_overlaps_u16, rust::overlaps_u16 as rust_overlaps_u16};

    for &(w, h) in OVERLAP_SIZES {
        let src_stride = w + 5;
        let dest_stride = w + 3;
        let window_stride = w + 7;
        let src = build_u16_src(w, h, src_stride);
        let window = build_window(w, h, window_stride);

        let mut rust_dest = vec![0_u32; dest_stride * h];
        for (i, value) in rust_dest.iter_mut().enumerate() {
            *value = ((i * 257 + 11) & 0xffff) as u32;
        }
        let mut avx_dest = rust_dest.clone();

        dispatch_overlaps_u16!(
            rust_overlaps_u16,
            w,
            h,
            rust_dest.as_mut_ptr().cast(),
            nz(dest_stride * size_of::<u32>()),
            src.as_ptr().cast(),
            nz(src_stride * size_of::<u16>()),
            window.as_ptr(),
            nz(window_stride)
        );
        dispatch_overlaps_u16!(
            avx2_overlaps_u16,
            w,
            h,
            avx_dest.as_mut_ptr().cast(),
            nz(dest_stride * size_of::<u32>()),
            src.as_ptr().cast(),
            nz(src_stride * size_of::<u16>()),
            window.as_ptr(),
            nz(window_stride)
        );

        assert_eq!(avx_dest, rust_dest, "failed at {w}x{h}");
    }
}

#[test]
fn to_pixels_u32_to_u16_uses_byte_strides() {
    let mut dest = [0_u16; 8];
    let mut src = [0_u32; 20];
    src[0] = 32 * 100;
    src[1] = 32 * 200;
    src[3] = 32 * 300;
    src[4] = 32 * 400;

    unsafe {
        super::rust::to_pixels_u32_to_u16(
            dest.as_mut_ptr().cast(),
            nz(6),
            src.as_ptr().cast(),
            nz(12),
            nz(2),
            nz(2),
            NonZeroU8::new(16).expect("bit depth is non-zero"),
        );
    }

    assert_eq!(dest[0], 100);
    assert_eq!(dest[1], 200);
    assert_eq!(dest[3], 300);
    assert_eq!(dest[4], 400);
}
