#![allow(missing_docs)]

use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::sad::select_sad;

fn bench_get_sad_u8(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

fn bench_get_sad_u16(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

const SIZES: &[usize] = &[2, 4, 8, 16, 32, 64, 128];

fn bench_sad(c: &mut Criterion) {
    let mut group = c.benchmark_group("get_sad");

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_get_sad_u8(b, size, size)
        });

        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_get_sad_u16(b, size, size)
        });
    }
}

criterion_group!(benches, bench_sad);
criterion_main!(benches);
