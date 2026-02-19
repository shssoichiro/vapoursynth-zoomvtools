#![warn(clippy::indexing_slicing, reason = "hot loops, use get_dbg")]

use std::{
    cmp::{max, min},
    num::{NonZeroU8, NonZeroUsize},
};

use crate::util::{Pixel, get_dbg, get_dbg_mut};

pub(super) fn refine_horizontal_bicubic<T: Pixel>(
    dest: &mut [T],
    src: &[T],
    pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
    bits_per_sample: NonZeroU8,
) {
    let pixel_max = (1u32 << bits_per_sample.get()) - 1;
    let mut offset = 0;

    for _j in 0..height.get() {
        let src_row = get_dbg(get_dbg(src, offset..), ..width.get());
        let dest_row = get_dbg_mut(get_dbg_mut(dest, offset..), ..width.get());

        let a: u32 = get_dbg(src_row, 0).to_u32().expect("fits in u32");
        let b: u32 = get_dbg(src_row, 1).to_u32().expect("fits in u32");
        *get_dbg_mut(dest_row, 0) = T::from_u32_or_max_value((a + b + 1) / 2);
        for i in 1..(width.get() - 3) {
            let a: i32 = get_dbg(src_row, i - 1).to_i32().expect("fits in i32");
            let b: i32 = get_dbg(src_row, i).to_i32().expect("fits in i32");
            let c: i32 = get_dbg(src_row, i + 1).to_i32().expect("fits in i32");
            let d: i32 = get_dbg(src_row, i + 2).to_i32().expect("fits in i32");
            *get_dbg_mut(dest_row, i) = T::from_u32_or_max_value(min(
                pixel_max,
                max(0, (-(a + d) + (b + c) * 9 + 8) >> 4) as u32,
            ));
        }

        for i in (width.get() - 3)..(width.get() - 1) {
            let a: u32 = get_dbg(src_row, i).to_u32().expect("fits in u32");
            let b: u32 = get_dbg(src_row, i + 1).to_u32().expect("fits in u32");
            *get_dbg_mut(dest_row, i) = T::from_u32_or_max_value((a + b + 1) / 2);
        }

        *get_dbg_mut(dest_row, width.get() - 1) = *get_dbg(src_row, width.get() - 1);
        offset += pitch.get();
    }
}

pub(super) fn refine_vertical_bicubic<T: Pixel>(
    dest: &mut [T],
    src: &[T],
    pitch: NonZeroUsize,
    width: NonZeroUsize,
    height: NonZeroUsize,
    bits_per_sample: NonZeroU8,
) {
    let pixel_max = (1u32 << bits_per_sample.get()) - 1;
    let mut offset = 0;

    // first row
    for i in 0..width.get() {
        let a: u32 = get_dbg(src, offset + i).to_u32().expect("fits in u32");
        let b: u32 = get_dbg(src, offset + i + pitch.get())
            .to_u32()
            .expect("fits in u32");
        *get_dbg_mut(dest, offset + i) = T::from_u32_or_max_value((a + b + 1) / 2);
    }
    offset += pitch.get();

    for _j in 1..(height.get() - 3) {
        for i in 0..width.get() {
            let a: i32 = get_dbg(src, offset + i - pitch.get())
                .to_i32()
                .expect("fits in i32");
            let b: i32 = get_dbg(src, offset + i).to_i32().expect("fits in i32");
            let c: i32 = get_dbg(src, offset + i + pitch.get())
                .to_i32()
                .expect("fits in i32");
            let d: i32 = get_dbg(src, offset + i + pitch.get() * 2)
                .to_i32()
                .expect("fits in i32");
            *get_dbg_mut(dest, offset + i) = T::from_u32_or_max_value(min(
                pixel_max,
                max(0, (-(a + d) + (b + c) * 9 + 8) >> 4) as u32,
            ));
        }
        offset += pitch.get();
    }

    for _j in (height.get() - 3)..(height.get() - 1) {
        for i in 0..width.get() {
            let a: u32 = get_dbg(src, offset + i).to_u32().expect("fits in u32");
            let b: u32 = get_dbg(src, offset + i + pitch.get())
                .to_u32()
                .expect("fits in u32");
            *get_dbg_mut(dest, offset + i) = T::from_u32_or_max_value((a + b + 1) / 2);
        }

        offset += pitch.get();
    }

    // last row
    let dest_row = get_dbg_mut(get_dbg_mut(dest, offset..), ..width.get());
    let src_row = get_dbg(get_dbg(src, offset..), ..width.get());
    dest_row.copy_from_slice(src_row);
}
