use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::overlaps::{OverlapWindows, select_overlaps, select_to_pixels};

fn bench_overlaps_u8(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

fn bench_overlaps_u16(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

fn bench_to_pixels_u8(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

fn bench_to_pixels_u16(b: &mut Bencher, width: usize, height: usize, bits_per_sample: u8) {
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
    });
}

fn bench_overlaps(c: &mut Criterion) {
    const SIZES: &[usize] = &[2, 4, 8, 16, 32, 64, 128];

    let mut group = c.benchmark_group("overlaps");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_overlaps_u8(b, size, size)
        });

        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_overlaps_u16(b, size, size)
        });
    }
}

fn bench_to_pixels(c: &mut Criterion) {
    let mut group = c.benchmark_group("to_pixels");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_to_pixels_u8(b, size, size)
    });

    group.bench_function(BenchmarkId::new("10-bit", &dims), |b| {
        bench_to_pixels_u16(b, size, size, 10)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_to_pixels_u16(b, size, size, 16)
    });
}

criterion_group!(benches, bench_overlaps, bench_to_pixels);
criterion_main!(benches);
