use std::{
    hint::black_box,
    num::{NonZeroU8, NonZeroUsize},
};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::{
    filters::mv_finest::merge::{merge_4_planes_to_big, merge_16_planes_to_big},
    mv_plane::MVPlane,
    params::Subpel,
};

fn make_plane(resolution: NonZeroUsize, pel: Subpel, bits_per_sample: NonZeroU8) -> MVPlane {
    MVPlane::new(
        resolution,
        resolution,
        pel,
        0,
        0,
        bits_per_sample,
        0,
        resolution,
    )
    .unwrap()
}

fn bench_merge_4_planes_to_big_u8(c: &mut Criterion) {
    c.bench_function("merge_4_planes_to_big u8", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dst_pitch = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
        let dst_height = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
        let plane = make_plane(resolution, Subpel::Half, NonZeroU8::new(8).unwrap());
        let mut src = vec![0u8; 4 * resolution.get() * resolution.get()];
        let mut dst = vec![0u8; dst_pitch.get() * dst_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            merge_4_planes_to_big(
                black_box(&mut dst),
                black_box(dst_pitch),
                black_box(&src),
                black_box(&plane),
            )
        })
    });
}

fn bench_merge_4_planes_to_big_u16(c: &mut Criterion) {
    c.bench_function("merge_4_planes_to_big u16", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dst_pitch = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
        let dst_height = resolution.saturating_mul(NonZeroUsize::new(2).unwrap());
        let plane = make_plane(resolution, Subpel::Half, NonZeroU8::new(16).unwrap());
        let mut src = vec![0u16; 4 * resolution.get() * resolution.get()];
        let mut dst = vec![0u16; dst_pitch.get() * dst_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            merge_4_planes_to_big(
                black_box(&mut dst),
                black_box(dst_pitch),
                black_box(&src),
                black_box(&plane),
            )
        })
    });
}

fn bench_merge_16_planes_to_big_u8(c: &mut Criterion) {
    c.bench_function("merge_16_planes_to_big u8", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dst_pitch = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
        let dst_height = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
        let plane = make_plane(resolution, Subpel::Quarter, NonZeroU8::new(8).unwrap());
        let mut src = vec![0u8; 16 * resolution.get() * resolution.get()];
        let mut dst = vec![0u8; dst_pitch.get() * dst_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            merge_16_planes_to_big(
                black_box(&mut dst),
                black_box(dst_pitch),
                black_box(&src),
                black_box(&plane),
            )
        })
    });
}

fn bench_merge_16_planes_to_big_u16(c: &mut Criterion) {
    c.bench_function("merge_16_planes_to_big u16", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let resolution = NonZeroUsize::new(256).unwrap();
        let dst_pitch = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
        let dst_height = resolution.saturating_mul(NonZeroUsize::new(4).unwrap());
        let plane = make_plane(resolution, Subpel::Quarter, NonZeroU8::new(16).unwrap());
        let mut src = vec![0u16; 16 * resolution.get() * resolution.get()];
        let mut dst = vec![0u16; dst_pitch.get() * dst_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            merge_16_planes_to_big(
                black_box(&mut dst),
                black_box(dst_pitch),
                black_box(&src),
                black_box(&plane),
            )
        })
    });
}

criterion_group!(
    benches,
    bench_merge_4_planes_to_big_u8,
    bench_merge_4_planes_to_big_u16,
    bench_merge_16_planes_to_big_u8,
    bench_merge_16_planes_to_big_u16
);
criterion_main!(benches);
