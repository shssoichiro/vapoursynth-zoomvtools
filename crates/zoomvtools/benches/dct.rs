#![allow(missing_docs)]

use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::dct::DctHelper;

const SIZES: &[usize] = &[4, 8, 16, 32, 64, 128];

fn bench_pixels_to_float_src_u8(b: &mut Bencher, width: usize, height: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let src_pitch = width;
    let mut helper = DctHelper::new(width, height, NonZeroU8::new(8).unwrap()).unwrap();
    let mut src = vec![0u8; width.get() * height.get()];

    for p in &mut src {
        *p = rng.random();
    }

    b.iter(|| helper.pixels_to_float_src(black_box(&src), black_box(src_pitch)));
}

fn bench_pixels_to_float_src_u16(b: &mut Bencher, width: usize, height: usize, bits: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let src_pitch = width;
    let bits = NonZeroU8::new(bits).unwrap();
    let max_value = (1u32 << bits.get()) - 1;
    let mut helper = DctHelper::new(width, height, bits).unwrap();
    let mut src = vec![0u16; width.get() * height.get()];

    for p in &mut src {
        *p = u16::try_from(rng.random::<u32>() % (max_value + 1)).unwrap();
    }

    b.iter(|| helper.pixels_to_float_src(black_box(&src), black_box(src_pitch)));
}

fn bench_float_src_to_pixels_u8(b: &mut Bencher, width: usize, height: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let dst_pitch = width;
    let mut helper = DctHelper::new(width, height, NonZeroU8::new(8).unwrap()).unwrap();
    let mut dst = vec![0u8; width.get() * height.get()];

    for value in helper.src_dct_mut().iter_mut() {
        *value = f32::from(rng.random::<i16>());
    }

    b.iter(|| helper.float_src_to_pixels(black_box(&mut dst), black_box(dst_pitch)));
}

fn bench_float_src_to_pixels_u16(b: &mut Bencher, width: usize, height: usize, bits: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let dst_pitch = width;
    let bits = NonZeroU8::new(bits).unwrap();
    let mut helper = DctHelper::new(width, height, bits).unwrap();
    let mut dst = vec![0u16; width.get() * height.get()];

    for value in helper.src_dct_mut().iter_mut() {
        *value = rng.random::<f32>() * 65536.0 - 32768.0;
    }

    b.iter(|| helper.float_src_to_pixels(black_box(&mut dst), black_box(dst_pitch)));
}

fn bench_bytes_2d_u8(b: &mut Bencher, width: usize, height: usize) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let pitch = width;
    let mut helper = DctHelper::new(width, height, NonZeroU8::new(8).unwrap()).unwrap();
    let mut src = vec![0u8; width.get() * height.get()];
    let mut dst = vec![0u8; width.get() * height.get()];

    for pixel in &mut src {
        *pixel = rng.random();
    }

    b.iter(|| {
        helper
            .bytes_2d(
                black_box(&src),
                black_box(pitch),
                black_box(&mut dst),
                black_box(pitch),
            )
            .unwrap();
    });
}

fn bench_bytes_2d_u16(b: &mut Bencher, width: usize, height: usize, bits: u8) {
    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    let width = NonZeroUsize::new(width).unwrap();
    let height = NonZeroUsize::new(height).unwrap();
    let pitch = width;
    let bits = NonZeroU8::new(bits).unwrap();
    let max_value = (1u32 << bits.get()) - 1;
    let mut helper = DctHelper::new(width, height, bits).unwrap();
    let mut src = vec![0u16; width.get() * height.get()];
    let mut dst = vec![0u16; width.get() * height.get()];

    for pixel in &mut src {
        *pixel = u16::try_from(rng.random::<u32>() % (max_value + 1)).unwrap();
    }

    b.iter(|| {
        helper
            .bytes_2d(
                black_box(&src),
                black_box(pitch),
                black_box(&mut dst),
                black_box(pitch),
            )
            .unwrap();
    });
}

fn bench_pixels_to_float_src(c: &mut Criterion) {
    let mut group = c.benchmark_group("dct/pixels_to_float_src");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_pixels_to_float_src_u8(b, size, size)
        });
        group.bench_function(BenchmarkId::new("10-bit", &dims), |b| {
            bench_pixels_to_float_src_u16(b, size, size, 10)
        });
        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_pixels_to_float_src_u16(b, size, size, 16)
        });
    }
}

fn bench_float_src_to_pixels(c: &mut Criterion) {
    let mut group = c.benchmark_group("dct/float_src_to_pixels");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_float_src_to_pixels_u8(b, size, size)
        });
        group.bench_function(BenchmarkId::new("10-bit", &dims), |b| {
            bench_float_src_to_pixels_u16(b, size, size, 10)
        });
        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_float_src_to_pixels_u16(b, size, size, 16)
        });
    }
}

fn bench_bytes_2d(c: &mut Criterion) {
    let mut group = c.benchmark_group("dct/bytes_2d");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_bytes_2d_u8(b, size, size)
        });
        group.bench_function(BenchmarkId::new("10-bit", &dims), |b| {
            bench_bytes_2d_u16(b, size, size, 10)
        });
        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_bytes_2d_u16(b, size, size, 16)
        });
    }
}

criterion_group!(
    benches,
    bench_pixels_to_float_src,
    bench_float_src_to_pixels,
    bench_bytes_2d
);
criterion_main!(benches);
