#![allow(missing_docs)]

use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Bencher, BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use zoomvtools::degrain::select_degrain;

fn bench_degrain_u8<const RADIUS: usize>(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

fn bench_degrain_u16<const RADIUS: usize>(b: &mut Bencher, width: usize, height: usize) {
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
    });
}

const SIZES: &[usize] = &[2, 4, 8, 16, 32, 64, 128];

fn bench_degrain_radius<const R: usize>(c: &mut Criterion) {
    let mut group = c.benchmark_group(format!("degrain/radius={R}"));

    for &size in SIZES {
        let dims = format!("{size}x{size}");

        group.bench_function(BenchmarkId::new("8-bit", &dims), |b| {
            bench_degrain_u8::<R>(b, size, size)
        });

        group.bench_function(BenchmarkId::new("16-bit", &dims), |b| {
            bench_degrain_u16::<R>(b, size, size)
        });
    }
}

fn bench_degrain(c: &mut Criterion) {
    bench_degrain_radius::<1>(c);
    bench_degrain_radius::<3>(c);
}

criterion_group!(benches, bench_degrain);
criterion_main!(benches);
