use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::reduce::{
    reduce_average, reduce_bilinear, reduce_cubic, reduce_quadratic, reduce_triangle,
};

pub fn bench_reduce_average_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u8; dest_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u8; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_average(
            black_box(&mut dest),
            black_box(&src),
            black_box(dest_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_average_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u16; dest_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u16; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_average(
            black_box(&mut dest),
            black_box(&src),
            black_box(dest_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_bilinear_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u8; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u8; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_bilinear_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u16; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u16; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_bilinear(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_cubic_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u8; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u8; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_cubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_cubic_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u16; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u16; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_cubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_quadratic_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u8; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u8; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_quadratic(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_quadratic_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u16; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u16; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_quadratic(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_triangle_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u8; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u8; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_triangle(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

pub fn bench_reduce_triangle_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let src_resolution = NonZeroUsize::new(size).unwrap();
    let dest_resolution = NonZeroUsize::new(src_resolution.get() / 2).unwrap();
    let mut dest = vec![0u16; src_resolution.get() * dest_resolution.get()];
    let mut src = vec![0u16; src_resolution.get() * src_resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        reduce_triangle(
            black_box(&mut dest),
            black_box(&src),
            black_box(src_resolution),
            black_box(src_resolution),
            black_box(dest_resolution),
            black_box(dest_resolution),
        )
    });
}

fn bench_reduce_average(c: &mut Criterion) {
    let mut group = c.benchmark_group("reduce/average");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_reduce_average_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_reduce_average_16bit(b, size)
    });
}

fn bench_reduce_bilinear(c: &mut Criterion) {
    let mut group = c.benchmark_group("reduce/bilinear");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_reduce_bilinear_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_reduce_bilinear_16bit(b, size)
    });
}

fn bench_reduce_cubic(c: &mut Criterion) {
    let mut group = c.benchmark_group("reduce/cubic");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_reduce_cubic_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_reduce_cubic_16bit(b, size)
    });
}

fn bench_reduce_quadratic(c: &mut Criterion) {
    let mut group = c.benchmark_group("reduce/quadratic");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_reduce_quadratic_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_reduce_quadratic_16bit(b, size)
    });
}

fn bench_reduce_triangle(c: &mut Criterion) {
    let mut group = c.benchmark_group("reduce/triangle");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_reduce_triangle_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_reduce_triangle_16bit(b, size)
    });
}

criterion_group!(
    benches,
    bench_reduce_average,
    bench_reduce_bilinear,
    bench_reduce_cubic,
    bench_reduce_quadratic,
    bench_reduce_triangle
);
criterion_main!(benches);
