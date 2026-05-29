#![allow(missing_docs)]

use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::overlaps::{OverlapWindows, select_overlaps};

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

criterion_group!(benches, bench_overlaps);
criterion_main!(benches);
