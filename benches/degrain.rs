use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::degrain::select_degrain;

fn bench_degrain_u8<const RADIUS: usize>(
    c: &mut Criterion,
    name: &str,
    width: usize,
    height: usize,
) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let dest_stride_bytes = NonZeroUsize::new(width.get() * size_of::<u8>()).unwrap();
        let src_stride_bytes = NonZeroUsize::new(width.get() * size_of::<u8>()).unwrap();
        let mut dest = vec![0u8; width.get() * height.get()];
        let mut src = vec![0u8; width.get() * height.get()];
        let mut refs = Vec::with_capacity(RADIUS * 2);

        for p in dest.iter_mut() {
            *p = rng.random();
        }
        for p in src.iter_mut() {
            *p = rng.random();
        }
        for _ in 0..(RADIUS * 2) {
            let mut ref_ = vec![0u8; width.get() * height.get()];
            for p in ref_.iter_mut() {
                *p = rng.random();
            }
            refs.push(ref_);
        }

        let refs_ptrs = refs
            .iter()
            .map(|ref_| ref_.as_ptr().cast())
            .collect::<Vec<_>>();
        let refs_strides_bytes = vec![src_stride_bytes; RADIUS * 2];
        let w_src = 256;
        let w_refs = vec![0; RADIUS * 2];
        let degrain = select_degrain::<u8, RADIUS>(width, height);

        b.iter(|| unsafe {
            degrain(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_stride_bytes),
                black_box(src.as_ptr().cast()),
                black_box(src_stride_bytes),
                black_box(refs_ptrs.as_slice()),
                black_box(refs_strides_bytes.as_slice()),
                black_box(w_src),
                black_box(w_refs.as_slice()),
            )
        })
    });
}

fn bench_degrain_u16<const RADIUS: usize>(
    c: &mut Criterion,
    name: &str,
    width: usize,
    height: usize,
) {
    c.bench_function(name, |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let width = NonZeroUsize::new(width).unwrap();
        let height = NonZeroUsize::new(height).unwrap();
        let dest_stride_bytes = NonZeroUsize::new(width.get() * size_of::<u16>()).unwrap();
        let src_stride_bytes = NonZeroUsize::new(width.get() * size_of::<u16>()).unwrap();
        let mut dest = vec![0u16; width.get() * height.get()];
        let mut src = vec![0u16; width.get() * height.get()];
        let mut refs = Vec::with_capacity(RADIUS * 2);

        for p in dest.iter_mut() {
            *p = rng.random();
        }
        for p in src.iter_mut() {
            *p = rng.random();
        }
        for _ in 0..(RADIUS * 2) {
            let mut ref_ = vec![0u16; width.get() * height.get()];
            for p in ref_.iter_mut() {
                *p = rng.random();
            }
            refs.push(ref_);
        }

        let refs_ptrs = refs
            .iter()
            .map(|ref_| ref_.as_ptr().cast())
            .collect::<Vec<_>>();
        let refs_strides_bytes = vec![src_stride_bytes; RADIUS * 2];
        let w_src = 256;
        let w_refs = vec![0; RADIUS * 2];
        let degrain = select_degrain::<u16, RADIUS>(width, height);

        b.iter(|| unsafe {
            degrain(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_stride_bytes),
                black_box(src.as_ptr().cast()),
                black_box(src_stride_bytes),
                black_box(refs_ptrs.as_slice()),
                black_box(refs_strides_bytes.as_slice()),
                black_box(w_src),
                black_box(w_refs.as_slice()),
            )
        })
    });
}

pub fn bench_degrain_r1_8x8_8bit(c: &mut Criterion) {
    bench_degrain_u8::<1>(c, "degrain radius=1 8x8 8-bit", 8, 8);
}

pub fn bench_degrain_r1_8x8_16bit(c: &mut Criterion) {
    bench_degrain_u16::<1>(c, "degrain radius=1 8x8 16-bit", 8, 8);
}

pub fn bench_degrain_r1_16x16_8bit(c: &mut Criterion) {
    bench_degrain_u8::<1>(c, "degrain radius=1 16x16 8-bit", 16, 16);
}

pub fn bench_degrain_r1_16x16_16bit(c: &mut Criterion) {
    bench_degrain_u16::<1>(c, "degrain radius=1 16x16 16-bit", 16, 16);
}

pub fn bench_degrain_r1_32x32_8bit(c: &mut Criterion) {
    bench_degrain_u8::<1>(c, "degrain radius=1 32x32 8-bit", 32, 32);
}

pub fn bench_degrain_r1_32x32_16bit(c: &mut Criterion) {
    bench_degrain_u16::<1>(c, "degrain radius=1 32x32 16-bit", 32, 32);
}

pub fn bench_degrain_r3_8x8_8bit(c: &mut Criterion) {
    bench_degrain_u8::<3>(c, "degrain radius=3 8x8 8-bit", 8, 8);
}

pub fn bench_degrain_r3_8x8_16bit(c: &mut Criterion) {
    bench_degrain_u16::<3>(c, "degrain radius=3 8x8 16-bit", 8, 8);
}

pub fn bench_degrain_r3_16x16_8bit(c: &mut Criterion) {
    bench_degrain_u8::<3>(c, "degrain radius=3 16x16 8-bit", 16, 16);
}

pub fn bench_degrain_r3_16x16_16bit(c: &mut Criterion) {
    bench_degrain_u16::<3>(c, "degrain radius=3 16x16 16-bit", 16, 16);
}

pub fn bench_degrain_r3_32x32_8bit(c: &mut Criterion) {
    bench_degrain_u8::<3>(c, "degrain radius=3 32x32 8-bit", 32, 32);
}

pub fn bench_degrain_r3_32x32_16bit(c: &mut Criterion) {
    bench_degrain_u16::<3>(c, "degrain radius=3 32x32 16-bit", 32, 32);
}

criterion_group!(
    bench_degrain,
    bench_degrain_r1_8x8_8bit,
    bench_degrain_r1_8x8_16bit,
    bench_degrain_r1_16x16_8bit,
    bench_degrain_r1_16x16_16bit,
    bench_degrain_r1_32x32_8bit,
    bench_degrain_r1_32x32_16bit,
    bench_degrain_r3_8x8_8bit,
    bench_degrain_r3_8x8_16bit,
    bench_degrain_r3_16x16_8bit,
    bench_degrain_r3_16x16_16bit,
    bench_degrain_r3_32x32_8bit,
    bench_degrain_r3_32x32_16bit
);
criterion_main!(bench_degrain);
