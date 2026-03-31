use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::overlaps::{OverlapWindows, select_overlaps, select_to_pixels};

fn bench_overlaps_u8(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let dest_pitch = width;
        let window_pitch = width;
        let mut src = vec![0u8; width.get() * height.get()];
        let mut dest = vec![0u16; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        let overlap_windows = OverlapWindows::new(width, height, width.get() / 2, height.get() / 2);
        let window = overlap_windows.get_window(4);
        let overlaps = select_overlaps::<u8>(width, height);

        b.iter(|| unsafe {
            overlaps(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_pitch),
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(window.as_ptr()),
                black_box(window_pitch),
            )
        })
    });
}

fn bench_overlaps_u16(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let dest_pitch = width;
        let window_pitch = width;
        let mut src = vec![0u16; width.get() * height.get()];
        let mut dest = vec![0u32; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        let overlap_windows = OverlapWindows::new(width, height, width.get() / 2, height.get() / 2);
        let window = overlap_windows.get_window(4);
        let overlaps = select_overlaps::<u16>(width, height);

        b.iter(|| unsafe {
            overlaps(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_pitch),
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(window.as_ptr()),
                black_box(window_pitch),
            )
        })
    });
}

fn bench_to_pixels_u8(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let dest_pitch = width;
        let bits_per_sample = NonZeroU8::new(8).unwrap();
        let mut src = vec![0u16; width.get() * height.get()];
        let mut dest = vec![0u8; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        let to_pixels = select_to_pixels::<u8>();
        b.iter(|| unsafe {
            to_pixels(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_pitch),
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(width),
                black_box(height),
                black_box(bits_per_sample),
            )
        })
    });
}

fn bench_to_pixels_u16(
    c: &mut Criterion,
    name: &str,
    width: usize,
    height: usize,
    bits_per_sample: u8,
) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let dest_pitch = width;
        let bits_per_sample = NonZeroU8::new(bits_per_sample).unwrap();
        let max_source = ((1_u32 << bits_per_sample.get()) - 1) * 32;
        let mut src = vec![0u32; width.get() * height.get()];
        let mut dest = vec![0u16; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random::<u32>() % (max_source + 1);
        }

        let to_pixels = select_to_pixels::<u16>();
        b.iter(|| unsafe {
            to_pixels(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_pitch),
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(width),
                black_box(height),
                black_box(bits_per_sample),
            )
        })
    });
}

pub fn bench_overlaps_8x8_8bit(c: &mut Criterion) {
    bench_overlaps_u8(c, "overlaps 8x8 8-bit", 8, 8);
}

pub fn bench_overlaps_8x8_16bit(c: &mut Criterion) {
    bench_overlaps_u16(c, "overlaps 8x8 16-bit", 8, 8);
}

pub fn bench_overlaps_16x16_8bit(c: &mut Criterion) {
    bench_overlaps_u8(c, "overlaps 16x16 8-bit", 16, 16);
}

pub fn bench_overlaps_16x16_16bit(c: &mut Criterion) {
    bench_overlaps_u16(c, "overlaps 16x16 16-bit", 16, 16);
}

pub fn bench_overlaps_32x32_8bit(c: &mut Criterion) {
    bench_overlaps_u8(c, "overlaps 32x32 8-bit", 32, 32);
}

pub fn bench_overlaps_32x32_16bit(c: &mut Criterion) {
    bench_overlaps_u16(c, "overlaps 32x32 16-bit", 32, 32);
}

pub fn bench_to_pixels_8bit_256x256(c: &mut Criterion) {
    bench_to_pixels_u8(c, "to_pixels 8-bit 256x256", 256, 256);
}

pub fn bench_to_pixels_10bit_256x256(c: &mut Criterion) {
    bench_to_pixels_u16(c, "to_pixels 10-bit 256x256", 256, 256, 10);
}

pub fn bench_to_pixels_16bit_256x256(c: &mut Criterion) {
    bench_to_pixels_u16(c, "to_pixels 16-bit 256x256", 256, 256, 16);
}

criterion_group!(
    bench_overlaps,
    bench_overlaps_8x8_8bit,
    bench_overlaps_8x8_16bit,
    bench_overlaps_16x16_8bit,
    bench_overlaps_16x16_16bit,
    bench_overlaps_32x32_8bit,
    bench_overlaps_32x32_16bit
);
criterion_group!(
    bench_to_pixels,
    bench_to_pixels_8bit_256x256,
    bench_to_pixels_10bit_256x256,
    bench_to_pixels_16bit_256x256
);
criterion_main!(bench_overlaps, bench_to_pixels);
