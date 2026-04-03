use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::limit::select_limit_changes;

pub fn bench_limit_changes_8bit(c: &mut Criterion) {
    c.bench_function("limit_changes 8-bit", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dest_stride_bytes = NonZeroUsize::new(resolution.get() * size_of::<u8>()).unwrap();
        let src_stride_bytes = NonZeroUsize::new(resolution.get() * size_of::<u8>()).unwrap();
        let limit = 16;
        let mut dest = vec![0u8; resolution.get() * resolution.get()];
        let mut src = vec![0u8; resolution.get() * resolution.get()];

        for p in dest.iter_mut() {
            *p = rng.random();
        }
        for p in src.iter_mut() {
            *p = rng.random();
        }

        let limit_changes = select_limit_changes::<u8>();
        b.iter(|| unsafe {
            limit_changes(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_stride_bytes),
                black_box(src.as_ptr().cast()),
                black_box(src_stride_bytes),
                black_box(resolution),
                black_box(resolution),
                black_box(limit),
            )
        })
    });
}

pub fn bench_limit_changes_16bit(c: &mut Criterion) {
    c.bench_function("limit_changes 16-bit", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dest_stride_bytes = NonZeroUsize::new(resolution.get() * size_of::<u16>()).unwrap();
        let src_stride_bytes = NonZeroUsize::new(resolution.get() * size_of::<u16>()).unwrap();
        let limit = 16;
        let mut dest = vec![0u16; resolution.get() * resolution.get()];
        let mut src = vec![0u16; resolution.get() * resolution.get()];

        for p in dest.iter_mut() {
            *p = rng.random();
        }
        for p in src.iter_mut() {
            *p = rng.random();
        }

        let limit_changes = select_limit_changes::<u16>();
        b.iter(|| unsafe {
            limit_changes(
                black_box(dest.as_mut_ptr().cast()),
                black_box(dest_stride_bytes),
                black_box(src.as_ptr().cast()),
                black_box(src_stride_bytes),
                black_box(resolution),
                black_box(resolution),
                black_box(limit),
            )
        })
    });
}

criterion_group!(
    bench_limit_changes,
    bench_limit_changes_8bit,
    bench_limit_changes_16bit
);
criterion_main!(bench_limit_changes);
