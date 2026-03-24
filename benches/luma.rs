use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::util::select_luma_sum;

fn bench_luma_sum_u8(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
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
    });
}

fn bench_luma_sum_u16(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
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
    });
}

pub fn bench_luma_sum_4x4_8bit(c: &mut Criterion) {
    bench_luma_sum_u8(c, "luma_sum 4x4 8-bit", 4, 4);
}

pub fn bench_luma_sum_4x4_16bit(c: &mut Criterion) {
    bench_luma_sum_u16(c, "luma_sum 4x4 16-bit", 4, 4);
}

pub fn bench_luma_sum_8x8_8bit(c: &mut Criterion) {
    bench_luma_sum_u8(c, "luma_sum 8x8 8-bit", 8, 8);
}

pub fn bench_luma_sum_8x8_16bit(c: &mut Criterion) {
    bench_luma_sum_u16(c, "luma_sum 8x8 16-bit", 8, 8);
}

pub fn bench_luma_sum_16x16_8bit(c: &mut Criterion) {
    bench_luma_sum_u8(c, "luma_sum 16x16 8-bit", 16, 16);
}

pub fn bench_luma_sum_16x16_16bit(c: &mut Criterion) {
    bench_luma_sum_u16(c, "luma_sum 16x16 16-bit", 16, 16);
}

pub fn bench_luma_sum_32x32_8bit(c: &mut Criterion) {
    bench_luma_sum_u8(c, "luma_sum 32x32 8-bit", 32, 32);
}

pub fn bench_luma_sum_32x32_16bit(c: &mut Criterion) {
    bench_luma_sum_u16(c, "luma_sum 32x32 16-bit", 32, 32);
}

criterion_group!(
    bench_luma_sum,
    bench_luma_sum_4x4_8bit,
    bench_luma_sum_4x4_16bit,
    bench_luma_sum_8x8_8bit,
    bench_luma_sum_8x8_16bit,
    bench_luma_sum_16x16_8bit,
    bench_luma_sum_16x16_16bit,
    bench_luma_sum_32x32_8bit,
    bench_luma_sum_32x32_16bit
);
criterion_main!(bench_luma_sum);
