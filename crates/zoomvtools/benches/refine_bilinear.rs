#![allow(missing_docs)]

use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::refine::{
    refine_diagonal_bilinear, refine_horizontal_bilinear, refine_vertical_bilinear,
};

fn bench_refine_horizontal_bilinear_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_horizontal_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

fn bench_refine_horizontal_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_horizontal_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

fn bench_refine_vertical_bilinear_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_vertical_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

fn bench_refine_vertical_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_vertical_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

fn bench_refine_diagonal_bilinear_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let padded_width = resolution.get() + 1;
    let padded_height = resolution.get() + 1;
    let mut dest = vec![0u8; padded_width * (resolution.get() + 1)];
    let mut src = vec![0u8; padded_width * padded_height];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_diagonal_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(NonZeroUsize::new(padded_width).unwrap()),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

fn bench_refine_diagonal_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let padded_width = resolution.get() + 1;
    let padded_height = resolution.get() + 1;
    let mut dest = vec![0u16; padded_width * (resolution.get() + 1)];
    let mut src = vec![0u16; padded_width * padded_height];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_diagonal_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(NonZeroUsize::new(padded_width).unwrap()),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

fn bench_refine_bilinear(c: &mut Criterion) {
    let mut group = c.benchmark_group("refine/bilinear");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit vertical", &dims), |b| {
        bench_refine_vertical_bilinear_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bilinear_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit diagonal", &dims), |b| {
        bench_refine_diagonal_bilinear_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("10-bit vertical", &dims), |b| {
        bench_refine_vertical_bilinear_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("10-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bilinear_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("10-bit diagonal", &dims), |b| {
        bench_refine_diagonal_bilinear_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("16-bit vertical", &dims), |b| {
        bench_refine_vertical_bilinear_16bit(b, size, 16)
    });

    group.bench_function(BenchmarkId::new("16-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bilinear_16bit(b, size, 16)
    });

    group.bench_function(BenchmarkId::new("16-bit diagonal", &dims), |b| {
        bench_refine_diagonal_bilinear_16bit(b, size, 16)
    });
}

criterion_group!(benches, bench_refine_bilinear,);
criterion_main!(benches);
