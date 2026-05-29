#![allow(missing_docs)]

use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::luma::select_luma_sum;

fn bench_luma_sum_u8(b: &mut Bencher, width: usize, height: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let src_pitch = width;
    let mut src = vec![0u8; width.get() * height.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    let luma_sum = select_luma_sum::<u8>(width, height);
    b.iter(|| unsafe { luma_sum(black_box(src.as_ptr().cast()), black_box(src_pitch)) })
}

fn bench_luma_sum_u16(b: &mut Bencher, width: usize, height: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let src_pitch = width;
    let mut src = vec![0u16; width.get() * height.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    let luma_sum = select_luma_sum::<u16>(width, height);
    b.iter(|| unsafe { luma_sum(black_box(src.as_ptr().cast()), black_box(src_pitch)) })
}

const SIZES: &[usize] = &[4, 8, 16, 32, 64, 128];

fn bench_luma_sum(c: &mut Criterion) {
    let mut group = c.benchmark_group("luma_sum");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_luma_sum_u8(b, size, size)
        });

        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_luma_sum_u16(b, size, size)
        });
    }
}

criterion_group!(benches, bench_luma_sum);
criterion_main!(benches);
