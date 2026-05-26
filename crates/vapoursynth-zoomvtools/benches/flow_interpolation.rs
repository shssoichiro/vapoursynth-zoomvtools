use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro128StarStar;
use vapoursynth_zoomvtools::{filters::mv_flow_interpolation, params::Subpel};

fn make_plane_u8(_width: usize, height: usize, stride: usize, pel: Subpel) -> (Vec<u8>, isize) {
    let pel_log = pel.log();
    let scaled_stride = stride << pel_log;
    let scaled_height = height << pel_log;
    let pad = 96usize;
    let total_height = scaled_height + pad * 2;
    let mut plane = vec![0u8; scaled_stride * total_height + pad * 2];

    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    for p in &mut plane {
        *p = rng.random();
    }

    let origin_offset = (pad * scaled_stride + pad) as isize;
    (plane, origin_offset)
}

fn make_plane_u16(_width: usize, height: usize, stride: usize, pel: Subpel) -> (Vec<u16>, isize) {
    let pel_log = pel.log();
    let scaled_stride = stride << pel_log;
    let scaled_height = height << pel_log;
    let pad = 96usize;
    let total_height = scaled_height + pad * 2;
    let mut plane = vec![0u16; scaled_stride * total_height + pad * 2];

    let mut rng = Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes");
    for p in &mut plane {
        *p = rng.random();
    }

    let origin_offset = (pad * scaled_stride + pad) as isize;
    (plane, origin_offset)
}

#[allow(clippy::type_complexity, reason = "benchmark fixture")]
fn make_vectors_masks(
    width: usize,
    height: usize,
    vector_pitch: usize,
) -> (
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<i16>,
    Vec<u8>,
    Vec<u8>,
) {
    let len = vector_pitch * height;
    let mut vx_b = vec![0i16; len];
    let mut vx_f = vec![0i16; len];
    let mut vy_b = vec![0i16; len];
    let mut vy_f = vec![0i16; len];
    let mut vx_bb = vec![0i16; len];
    let mut vx_ff = vec![0i16; len];
    let mut vy_bb = vec![0i16; len];
    let mut vy_ff = vec![0i16; len];
    let mut mask_b = vec![0u8; len];
    let mut mask_f = vec![0u8; len];

    for y in 0..height {
        for x in 0..width {
            let index = y * vector_pitch + x;
            vx_b[index] = ((x * 5 + y * 3) % 15) as i16 - 7;
            vy_b[index] = ((x * 3 + y * 7) % 13) as i16 - 6;
            vx_f[index] = ((x * 7 + y * 2) % 17) as i16 - 8;
            vy_f[index] = ((x * 2 + y * 5) % 11) as i16 - 5;
            vx_bb[index] = ((x * 4 + y * 9) % 13) as i16 - 6;
            vy_bb[index] = ((x * 6 + y * 4) % 15) as i16 - 7;
            vx_ff[index] = ((x * 9 + y * 6) % 19) as i16 - 9;
            vy_ff[index] = ((x * 5 + y * 8) % 17) as i16 - 8;
            mask_b[index] = ((x * 31 + y * 17 + 47) & 0xff) as u8;
            mask_f[index] = ((x * 19 + y * 29 + 73) & 0xff) as u8;
        }
    }

    (
        vx_b, vx_f, vy_b, vy_f, vx_bb, vx_ff, vy_bb, vy_ff, mask_b, mask_f,
    )
}

fn bench_flow_inter_simple_u8(c: &mut Criterion) {
    c.bench_function("flow_inter_simple u8 midpoint", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 16;
        let vector_pitch = width + 8;
        let backward_stride = width + 31;
        let forward_stride = width + 29;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) = make_plane_u8(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u8(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u8; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter_simple(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(128),
                black_box(pel),
            )
        })
    });
}

fn bench_flow_inter_simple_u16(c: &mut Criterion) {
    c.bench_function("flow_inter_simple u16 generic", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 8;
        let vector_pitch = width + 6;
        let backward_stride = width + 33;
        let forward_stride = width + 27;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) =
            make_plane_u16(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u16(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u16; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter_simple(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(167),
                black_box(pel),
            )
        })
    });
}

fn bench_flow_inter_u8(c: &mut Criterion) {
    c.bench_function("flow_inter u8", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 16;
        let vector_pitch = width + 8;
        let backward_stride = width + 25;
        let forward_stride = width + 29;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) = make_plane_u8(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u8(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u8; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(113),
                black_box(pel),
            )
        })
    });
}

fn bench_flow_inter_u16(c: &mut Criterion) {
    c.bench_function("flow_inter u16", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 8;
        let vector_pitch = width + 5;
        let backward_stride = width + 31;
        let forward_stride = width + 23;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) =
            make_plane_u16(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u16(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, _vx_bb, _vx_ff, _vy_bb, _vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u16; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(173),
                black_box(pel),
            )
        })
    });
}

fn bench_flow_inter_extra_u8(c: &mut Criterion) {
    c.bench_function("flow_inter_extra u8", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 16;
        let vector_pitch = width + 8;
        let backward_stride = width + 27;
        let forward_stride = width + 29;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) = make_plane_u8(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u8(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, vx_bb, vx_ff, vy_bb, vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u8; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter_extra(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(89),
                black_box(pel),
                black_box(&vx_bb),
                black_box(&vx_ff),
                black_box(&vy_bb),
                black_box(&vy_ff),
            )
        })
    });
}

fn bench_flow_inter_extra_u16(c: &mut Criterion) {
    c.bench_function("flow_inter_extra u16", |b| {
        let width = 128usize;
        let height = 72usize;
        let dst_stride = width + 8;
        let vector_pitch = width + 7;
        let backward_stride = width + 21;
        let forward_stride = width + 33;
        let pel = Subpel::Quarter;

        let (backward, backward_origin_offset) =
            make_plane_u16(width, height, backward_stride, pel);
        let (forward, forward_origin_offset) = make_plane_u16(width, height, forward_stride, pel);
        let (vx_b, vx_f, vy_b, vy_f, vx_bb, vx_ff, vy_bb, vy_ff, mask_b, mask_f) =
            make_vectors_masks(width, height, vector_pitch);
        let mut dst = vec![0u16; dst_stride * height];

        b.iter(|| {
            mv_flow_interpolation::flow_inter_extra(
                black_box(&mut dst),
                black_box(dst_stride),
                black_box(&backward),
                black_box(backward_stride),
                black_box(backward_origin_offset),
                black_box(&forward),
                black_box(forward_stride),
                black_box(forward_origin_offset),
                black_box(&vx_b),
                black_box(&vx_f),
                black_box(&vy_b),
                black_box(&vy_f),
                black_box(&mask_b),
                black_box(&mask_f),
                black_box(vector_pitch),
                black_box(width),
                black_box(height),
                black_box(193),
                black_box(pel),
                black_box(&vx_bb),
                black_box(&vx_ff),
                black_box(&vy_bb),
                black_box(&vy_ff),
            )
        })
    });
}

#[allow(clippy::too_many_lines, reason = "criterion registration")]
fn bench_flow_interpolation(c: &mut Criterion) {
    bench_flow_inter_simple_u8(c);
    bench_flow_inter_simple_u16(c);
    bench_flow_inter_u8(c);
    bench_flow_inter_u16(c);
    bench_flow_inter_extra_u8(c);
    bench_flow_inter_extra_u16(c);
}

criterion_group!(benches, bench_flow_interpolation);
criterion_main!(benches);
