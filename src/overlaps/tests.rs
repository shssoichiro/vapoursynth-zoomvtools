#![allow(clippy::unwrap_used, reason = "allow in test files")]
#![allow(clippy::undocumented_unsafe_blocks, reason = "allow in test files")]
#![allow(clippy::indexing_slicing, reason = "allow in test files")]

use std::{num::NonZeroUsize, slice};

fn nz(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).expect("test value must be non-zero")
}

#[test]
fn overlaps_u8_uses_byte_strides() {
    let mut dest = [0_u8; 32];
    let mut src = [0_u8; 8];
    src[0] = 10;
    src[1] = 20;
    src[4] = 30;
    src[5] = 40;

    let window = [64_u16; 4];

    // SAFETY: Buffers are valid for the configured widths/heights/strides.
    unsafe {
        super::rust::overlaps_u8::<2, 2>(
            dest.as_mut_ptr(),
            nz(8),
            src.as_ptr(),
            nz(4),
            window.as_ptr(),
            nz(2),
        );
    }

    // SAFETY: `dest` is aligned and sized to hold at least 16 u16 values.
    let dest_u16 = unsafe { slice::from_raw_parts(dest.as_ptr().cast::<u16>(), 16) };
    assert_eq!(dest_u16[0], 10);
    assert_eq!(dest_u16[1], 20);
    assert_eq!(dest_u16[4], 30);
    assert_eq!(dest_u16[5], 40);
}

#[test]
fn overlaps_u16_uses_byte_strides() {
    let mut dest = [0_u8; 64];
    let mut src = [0_u16; 16];
    src[0] = 100;
    src[1] = 200;
    src[4] = 300;
    src[5] = 400;

    let window = [64_u16; 4];

    // SAFETY: Buffers are valid for the configured widths/heights/strides.
    unsafe {
        super::rust::overlaps_u16::<2, 2>(
            dest.as_mut_ptr(),
            nz(8),
            src.as_ptr().cast(),
            nz(8),
            window.as_ptr(),
            nz(2),
        );
    }

    // SAFETY: `dest` is aligned and sized to hold at least 16 u32 values.
    let dest_u32 = unsafe { slice::from_raw_parts(dest.as_ptr().cast::<u32>(), 16) };
    assert_eq!(dest_u32[0], 100);
    assert_eq!(dest_u32[1], 200);
    assert_eq!(dest_u32[2], 300);
    assert_eq!(dest_u32[3], 400);
}

#[test]
fn to_pixels_u32_to_u16_uses_byte_strides() {
    let mut dest = [0_u16; 8];
    let mut src = [0_u32; 20];
    src[0] = 32 * 100;
    src[1] = 32 * 200;
    src[3] = 32 * 300;
    src[4] = 32 * 400;

    // SAFETY: Buffers are valid for the configured widths/heights/strides.
    unsafe {
        super::rust::to_pixels_u32_to_u16(
            dest.as_mut_ptr().cast(),
            nz(6),
            src.as_ptr().cast(),
            nz(12),
            nz(2),
            nz(2),
            std::num::NonZeroU8::new(16).expect("bit depth is non-zero"),
        );
    }

    assert_eq!(dest[0], 100);
    assert_eq!(dest[1], 200);
    assert_eq!(dest[3], 300);
    assert_eq!(dest[4], 400);
}
