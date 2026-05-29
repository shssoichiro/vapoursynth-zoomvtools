#![allow(missing_docs)]

use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::{Subpel, mv_plane::MVPlane};

fn bench_refine_ext_pel2_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_2x_resolution = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
    let mut dest = vec![0u8; 4 * resolution.get() * resolution.get()];
    let mut src = vec![0u8; src_2x_resolution.get() * src_2x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Half),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(8).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel2(
            black_box(&src),
            black_box(src_2x_resolution),
            black_box(false),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel2_8bit_padded(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_2x_resolution = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
    let mut dest = vec![0u8; 4 * resolution.get() * resolution.get()];
    let mut src = vec![0u8; src_2x_resolution.get() * src_2x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Half),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(8).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel2(
            black_box(&src),
            black_box(src_2x_resolution),
            black_box(true),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel2_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_2x_resolution = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
    let mut dest = vec![0u16; 4 * resolution.get() * resolution.get()];
    let mut src = vec![0u16; src_2x_resolution.get() * src_2x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Half),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(16).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel2(
            black_box(&src),
            black_box(src_2x_resolution),
            black_box(false),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel2_16bit_padded(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_2x_resolution = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
    let mut dest = vec![0u16; 4 * resolution.get() * resolution.get()];
    let mut src = vec![0u16; src_2x_resolution.get() * src_2x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Half),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(16).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel2(
            black_box(&src),
            black_box(src_2x_resolution),
            black_box(true),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel4_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_4x_resolution = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
    let mut dest = vec![0u8; 16 * resolution.get() * resolution.get()];
    let mut src = vec![0u8; src_4x_resolution.get() * src_4x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Quarter),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(8).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel4(
            black_box(&src),
            black_box(src_4x_resolution),
            black_box(false),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel4_8bit_padded(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_4x_resolution = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
    let mut dest = vec![0u8; 16 * resolution.get() * resolution.get()];
    let mut src = vec![0u8; src_4x_resolution.get() * src_4x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Quarter),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(8).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel4(
            black_box(&src),
            black_box(src_4x_resolution),
            black_box(true),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel4_16bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_4x_resolution = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
    let mut dest = vec![0u16; 16 * resolution.get() * resolution.get()];
    let mut src = vec![0u16; src_4x_resolution.get() * src_4x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Quarter),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(16).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel4(
            black_box(&src),
            black_box(src_4x_resolution),
            black_box(false),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel4_16bit_padded(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let src_4x_resolution = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
    let mut dest = vec![0u16; 16 * resolution.get() * resolution.get()];
    let mut src = vec![0u16; src_4x_resolution.get() * src_4x_resolution.get()];
    let mut mvp = MVPlane::new(
        black_box(resolution),
        black_box(resolution),
        black_box(Subpel::Quarter),
        black_box(0),
        black_box(0),
        black_box(NonZeroU8::new(16).unwrap()),
        black_box(0),
        black_box(resolution),
    )
    .unwrap();

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        mvp.refine_ext_pel4(
            black_box(&src),
            black_box(src_4x_resolution),
            black_box(true),
            black_box(&mut dest),
        )
    });
}

fn bench_refine_ext_pel2(c: &mut Criterion) {
    let mut group = c.benchmark_group("refine/ext/pel2");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_refine_ext_pel2_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit padded", &dims), |b| {
        bench_refine_ext_pel2_8bit_padded(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_refine_ext_pel2_16bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit padded", &dims), |b| {
        bench_refine_ext_pel2_16bit_padded(b, size)
    });
}

fn bench_refine_ext_pel4(c: &mut Criterion) {
    let mut group = c.benchmark_group("refine/ext/pel4");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
        bench_refine_ext_pel4_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit padded", &dims), |b| {
        bench_refine_ext_pel4_8bit_padded(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
        bench_refine_ext_pel4_16bit(b, size)
    });

    group.bench_function(BenchmarkId::new("16-bit padded", &dims), |b| {
        bench_refine_ext_pel4_16bit_padded(b, size)
    });
}

criterion_group!(benches, bench_refine_ext_pel2, bench_refine_ext_pel4,);
criterion_main!(benches);
