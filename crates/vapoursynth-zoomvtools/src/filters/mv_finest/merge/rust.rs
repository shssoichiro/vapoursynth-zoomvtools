#![allow(
    dead_code,
    reason = "merge helpers are bench/test-only after core migration"
)]

use std::num::NonZeroUsize;

use crate::{mv_plane::MVPlane, util::Pixel};
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;

fn merge_planes_to_big<T: Pixel, const PEL: usize>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    let dst_pitch = dst_pitch.get();

    for y in 0..plane.padded_height.get() {
        for sub_y in 0..PEL {
            let dst_row = (y * PEL + sub_y) * dst_pitch;
            for x in 0..plane.padded_width.get() {
                for sub_x in 0..PEL {
                    let src_offset = plane.get_absolute_pix_offset_pel::<PEL>(
                        (x * PEL + sub_x) as i32,
                        (y * PEL + sub_y) as i32,
                    );
                    *semisafe_get_mut(dst, dst_row + x * PEL + sub_x) =
                        *semisafe_get(src, src_offset);
                }
            }
        }
    }
}

pub(super) fn merge_4_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    merge_planes_to_big::<T, 2>(dst, dst_pitch, src, plane);
}

pub(super) fn merge_16_planes_to_big<T: Pixel>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    merge_planes_to_big::<T, 4>(dst, dst_pitch, src, plane);
}
