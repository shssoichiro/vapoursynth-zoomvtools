use std::{hint::black_box, num::NonZeroUsize};

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::{params::Subpel, resize::SimpleResize};

pub fn bench_simple_resize_8bit(c: &mut Criterion) {
    c.bench_function("simple_resize 8-bit", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let src_width = NonZeroUsize::new(128).unwrap();
        let src_height = NonZeroUsize::new(128).unwrap();
        let dest_width = NonZeroUsize::new(256).unwrap();
        let dest_height = NonZeroUsize::new(256).unwrap();
        let limit_width = dest_width;
        let limit_height = dest_height;

        let resizer = SimpleResize::new::<u8>(
            dest_width,
            dest_height,
            src_width,
            src_height,
            limit_width,
            limit_height,
            Subpel::Full,
        );

        let mut src = vec![0u8; src_width.get() * src_height.get()];
        let mut dest = vec![0u8; dest_width.get() * dest_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            resizer.resize(
                black_box(&mut dest),
                black_box(dest_width),
                black_box(&src),
                black_box(src_width),
                black_box(false),
            )
        })
    });
}

pub fn bench_simple_resize_16bit(c: &mut Criterion) {
    c.bench_function("simple_resize 16-bit", |b| {
        let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
        let src_width = NonZeroUsize::new(128).unwrap();
        let src_height = NonZeroUsize::new(128).unwrap();
        let dest_width = NonZeroUsize::new(256).unwrap();
        let dest_height = NonZeroUsize::new(256).unwrap();
        let limit_width = dest_width;
        let limit_height = dest_height;

        let resizer = SimpleResize::new::<u16>(
            dest_width,
            dest_height,
            src_width,
            src_height,
            limit_width,
            limit_height,
            Subpel::Full,
        );

        let mut src = vec![0u16; src_width.get() * src_height.get()];
        let mut dest = vec![0u16; dest_width.get() * dest_height.get()];

        for p in src.iter_mut() {
            *p = rng.random();
        }

        b.iter(|| {
            resizer.resize(
                black_box(&mut dest),
                black_box(dest_width),
                black_box(&src),
                black_box(src_width),
                black_box(false),
            )
        })
    });
}

criterion_group!(
    bench_simple_resize,
    bench_simple_resize_8bit,
    bench_simple_resize_16bit
);
criterion_main!(bench_simple_resize);
