use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::util::select_sad;

fn bench_get_sad_u8(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let ref_pitch = width;
        let mut src = vec![0u8; width.get() * height.get()];
        let mut ref_ = vec![0u8; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }
        for p in ref_.iter_mut() {
            *p = rng.random();
        }

        let get_sad = select_sad::<u8>(width, height);
        b.iter(|| unsafe {
            get_sad(
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(ref_.as_ptr().cast()),
                black_box(ref_pitch),
            )
        })
    });
}

fn bench_get_sad_u16(c: &mut Criterion, name: &str, width: usize, height: usize) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let src_pitch = width;
        let ref_pitch = width;
        let mut src = vec![0u16; width.get() * height.get()];
        let mut ref_ = vec![0u16; width.get() * height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }
        for p in ref_.iter_mut() {
            *p = rng.random();
        }

        let get_sad = select_sad::<u16>(width, height);
        b.iter(|| unsafe {
            get_sad(
                black_box(src.as_ptr().cast()),
                black_box(src_pitch),
                black_box(ref_.as_ptr().cast()),
                black_box(ref_pitch),
            )
        })
    });
}

pub fn bench_get_sad_4x4_8bit(c: &mut Criterion) {
    bench_get_sad_u8(c, "get_sad 4x4 8-bit", 4, 4);
}

pub fn bench_get_sad_4x4_16bit(c: &mut Criterion) {
    bench_get_sad_u16(c, "get_sad 4x4 16-bit", 4, 4);
}

pub fn bench_get_sad_8x8_8bit(c: &mut Criterion) {
    bench_get_sad_u8(c, "get_sad 8x8 8-bit", 8, 8);
}

pub fn bench_get_sad_8x8_16bit(c: &mut Criterion) {
    bench_get_sad_u16(c, "get_sad 8x8 16-bit", 8, 8);
}

pub fn bench_get_sad_16x16_8bit(c: &mut Criterion) {
    bench_get_sad_u8(c, "get_sad 16x16 8-bit", 16, 16);
}

pub fn bench_get_sad_16x16_16bit(c: &mut Criterion) {
    bench_get_sad_u16(c, "get_sad 16x16 16-bit", 16, 16);
}

pub fn bench_get_sad_32x32_8bit(c: &mut Criterion) {
    bench_get_sad_u8(c, "get_sad 32x32 8-bit", 32, 32);
}

pub fn bench_get_sad_32x32_16bit(c: &mut Criterion) {
    bench_get_sad_u16(c, "get_sad 32x32 16-bit", 32, 32);
}

criterion_group!(
    bench_get_sad,
    bench_get_sad_4x4_8bit,
    bench_get_sad_4x4_16bit,
    bench_get_sad_8x8_8bit,
    bench_get_sad_8x8_16bit,
    bench_get_sad_16x16_8bit,
    bench_get_sad_16x16_16bit,
    bench_get_sad_32x32_8bit,
    bench_get_sad_32x32_16bit
);
criterion_main!(bench_get_sad);
