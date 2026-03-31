use std::{
    cmp::min,
    num::{NonZeroU8, NonZeroUsize},
    slice,
};

pub unsafe fn overlaps_u8<const WIDTH: usize, const HEIGHT: usize>(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    window: *const u16,
    window_pitch: NonZeroUsize,
) {
    // pWin from 0 to 2048
    for j in 0..HEIGHT {
        let src = slice::from_raw_parts(src.cast::<u8>().add(j * src_pitch.get()), WIDTH);
        let dest = slice::from_raw_parts_mut(dest.cast::<u16>().add(j * dest_pitch.get()), WIDTH);
        let win = slice::from_raw_parts(window.add(j * window_pitch.get()), WIDTH);

        for ((src, dest), win) in src.iter().zip(dest.iter_mut()).zip(win.iter()) {
            // intermediate cast needed to avoid overflow
            *dest += ((*src as u32 * *win as u32) >> 6) as u16;
        }
    }
}

pub unsafe fn overlaps_u16<const WIDTH: usize, const HEIGHT: usize>(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    window: *const u16,
    window_pitch: NonZeroUsize,
) {
    // pWin from 0 to 2048
    for j in 0..HEIGHT {
        let src = slice::from_raw_parts(src.cast::<u16>().add(j * src_pitch.get()), WIDTH);
        let dest = slice::from_raw_parts_mut(dest.cast::<u32>().add(j * dest_pitch.get()), WIDTH);
        let win = slice::from_raw_parts(window.add(j * window_pitch.get()), WIDTH);

        for ((src, dest), win) in src.iter().zip(dest.iter_mut()).zip(win.iter()) {
            *dest += (*src as u32 * *win as u32) >> 6;
        }
    }
}

pub unsafe fn to_pixels_u16_to_u8(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
    _bits_per_sample: NonZeroU8,
) {
    for h in 0..height.get() {
        let src = slice::from_raw_parts(src.cast::<u16>().add(h * src_pitch.get()), width.get());
        let dest =
            slice::from_raw_parts_mut(dest.cast::<u8>().add(h * dest_pitch.get()), width.get());

        for (src, dest) in src.iter().zip(dest.iter_mut()) {
            let a = (*src as i32 + 16) >> 5;
            *dest = (a | ((255 - a) >> (i32::BITS - 1))) as u8;
        }
    }
}

pub unsafe fn to_pixels_u32_to_u16(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
    bits_per_sample: NonZeroU8,
) {
    let pixel_max: i32 = (1 << bits_per_sample.get()) - 1;
    for h in 0..height.get() {
        let src = slice::from_raw_parts(src.cast::<u32>().add(h * src_pitch.get()), width.get());
        let dest =
            slice::from_raw_parts_mut(dest.cast::<u16>().add(h * dest_pitch.get()), width.get());

        for (src, dest) in src.iter().zip(dest.iter_mut()) {
            let a = (*src as i32 + 16) >> 5;
            *dest = min(pixel_max, a) as u16;
        }
    }
}
