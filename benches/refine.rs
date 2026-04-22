use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::{
    mv_plane::MVPlane,
    params::Subpel,
    refine::{
        refine_diagonal_bilinear, refine_horizontal_bicubic, refine_horizontal_bilinear,
        refine_horizontal_wiener, refine_vertical_bicubic, refine_vertical_bilinear,
        refine_vertical_wiener,
    },
};

pub fn bench_refine_ext_pel2_8bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel2_8bit_padded(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel2_16bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel2_16bit_padded(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel4_8bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel4_8bit_padded(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel4_16bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_ext_pel4_16bit_padded(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_horizontal_bilinear_8bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_horizontal_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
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

pub fn bench_refine_vertical_bilinear_8bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_vertical_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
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

pub fn bench_refine_diagonal_bilinear_8bit(b: &mut Bencher, size: usize) {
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

pub fn bench_refine_diagonal_bilinear_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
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

pub fn bench_refine_horizontal_bicubic_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_horizontal_bicubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

pub fn bench_refine_horizontal_bicubic_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_horizontal_bicubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

pub fn bench_refine_vertical_bicubic_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_vertical_bicubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

pub fn bench_refine_vertical_bicubic_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_vertical_bicubic(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

pub fn bench_refine_horizontal_wiener_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_horizontal_wiener(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

pub fn bench_refine_horizontal_wiener_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_horizontal_wiener(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
        )
    });
}

pub fn bench_refine_vertical_wiener_8bit(b: &mut Bencher, size: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u8; resolution.get() * resolution.get()];
    let mut src = vec![0u8; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random();
    }

    b.iter(|| {
        refine_vertical_wiener(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(8).unwrap()),
        )
    });
}

pub fn bench_refine_vertical_wiener_16bit(b: &mut Bencher, size: usize, bit_depth: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let resolution = NonZeroUsize::new(size).unwrap();
    let mut dest = vec![0u16; resolution.get() * resolution.get()];
    let mut src = vec![0u16; resolution.get() * resolution.get()];

    for p in src.iter_mut() {
        *p = rng.random::<u16>() & ((1 << bit_depth) - 1);
    }

    b.iter(|| {
        refine_vertical_wiener(
            black_box(&mut dest),
            black_box(&src),
            black_box(resolution),
            black_box(resolution),
            black_box(resolution),
            black_box(NonZeroU8::new(bit_depth).unwrap()),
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
        bench_refine_ext_pel2_16bit(b, size)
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
        bench_refine_ext_pel4_16bit(b, size)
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

fn bench_refine_bicubic(c: &mut Criterion) {
    let mut group = c.benchmark_group("refine/bicubic");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit vertical", &dims), |b| {
        bench_refine_vertical_bicubic_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bicubic_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("10-bit vertical", &dims), |b| {
        bench_refine_vertical_bicubic_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("10-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bicubic_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("16-bit vertical", &dims), |b| {
        bench_refine_vertical_bicubic_16bit(b, size, 16)
    });

    group.bench_function(BenchmarkId::new("16-bit horizontal", &dims), |b| {
        bench_refine_horizontal_bicubic_16bit(b, size, 16)
    });
}

fn bench_refine_wiener(c: &mut Criterion) {
    let mut group = c.benchmark_group("refine/wiener");

    let size = 256;
    let dims = format!("{size}x{size}");

    group.bench_function(BenchmarkId::new("8-bit vertical", &dims), |b| {
        bench_refine_vertical_wiener_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("8-bit horizontal", &dims), |b| {
        bench_refine_horizontal_wiener_8bit(b, size)
    });

    group.bench_function(BenchmarkId::new("10-bit vertical", &dims), |b| {
        bench_refine_vertical_wiener_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("10-bit horizontal", &dims), |b| {
        bench_refine_horizontal_wiener_16bit(b, size, 10)
    });

    group.bench_function(BenchmarkId::new("16-bit vertical", &dims), |b| {
        bench_refine_vertical_wiener_16bit(b, size, 16)
    });

    group.bench_function(BenchmarkId::new("16-bit horizontal", &dims), |b| {
        bench_refine_horizontal_wiener_16bit(b, size, 16)
    });
}

criterion_group!(
    benches,
    bench_refine_ext_pel2,
    bench_refine_ext_pel4,
    bench_refine_bilinear,
    bench_refine_bicubic,
    bench_refine_wiener,
);
criterion_main!(benches);
