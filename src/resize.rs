mod rust;

use std::{
    cmp::{max, min},
    num::NonZeroUsize,
};

use crate::{params::Subpel, util::Pixel};

pub(crate) const SIMPLE_RESIZE_WEIGHT_SHIFT: i32 = 14;
pub(crate) const SIMPLE_RESIZE_WEIGHT_MAX: i32 = 1 << SIMPLE_RESIZE_WEIGHT_SHIFT;
pub(crate) const SIMPLE_RESIZE_WEIGHT_HALF: i32 = SIMPLE_RESIZE_WEIGHT_MAX / 2;

pub struct SimpleResize {
    dest_width: NonZeroUsize,
    dest_height: NonZeroUsize,
    src_width: NonZeroUsize,
    #[expect(dead_code)]
    src_height: NonZeroUsize,
    // Used only to limit the vectors in the 16 bit resizer.
    // dst_width and dst_height are usually the padded dimensions.
    // The two below are the unpadded dimensions, i.e. the actual frame size.
    limit_width: NonZeroUsize,
    limit_height: NonZeroUsize,
    pel: Subpel,

    vertical_offsets: Box<[usize]>,
    vertical_weights: Box<[i32]>,
    horizontal_offsets: Box<[usize]>,
    horizontal_weights: Box<[i32]>,

    resize_fn: SimpleResizeFn,
}

impl SimpleResize {
    pub fn new<T: Pixel>(
        dest_width: NonZeroUsize,
        dest_height: NonZeroUsize,
        src_width: NonZeroUsize,
        src_height: NonZeroUsize,
        limit_width: NonZeroUsize,
        limit_height: NonZeroUsize,
        pel: Subpel,
    ) -> Self {
        let (vertical_offsets, vertical_weights) = Self::init_tables(dest_height, src_height);
        let (horizontal_offsets, horizontal_weights) = Self::init_tables(dest_width, src_width);

        let resize_fn = match size_of::<T>() {
            1 => rust::simple_resize::<u8>,
            2 => rust::simple_resize::<u16>,
            _ => unreachable!(),
        };

        Self {
            dest_width,
            dest_height,
            src_width,
            src_height,
            limit_width,
            limit_height,
            pel,
            vertical_offsets,
            vertical_weights,
            horizontal_offsets,
            horizontal_weights,
            resize_fn,
        }
    }

    fn init_tables(out_size: NonZeroUsize, in_size: NonZeroUsize) -> (Box<[usize]>, Box<[i32]>) {
        let out_size = out_size.get();
        let in_size = in_size.get();

        let left_most = 0.5f32;
        let right_most = in_size as f32 - 0.5;

        let leftmost_idx = max(left_most as usize, 0);
        let rightmost_idx = min(right_most as usize, in_size - 1);

        let mut offsets = Vec::with_capacity(out_size);
        let mut weights = Vec::with_capacity(out_size);
        for i in 0..out_size {
            let position = (i as f32 + 0.5) * in_size as f32 / out_size as f32;
            let (offset, weight) = if position <= left_most {
                (leftmost_idx, 0.0f32)
            } else if position >= right_most {
                (rightmost_idx - 1, 1.0f32)
            } else {
                let offset = (position - left_most) as usize;
                (offset, position - left_most - offset as f32)
            };
            offsets.push(offset);
            weights.push((weight * SIMPLE_RESIZE_WEIGHT_MAX as f32) as i32);
        }

        (offsets.into_boxed_slice(), weights.into_boxed_slice())
    }

    pub fn resize<T: Pixel>(
        &self,
        dest: &mut [T],
        dest_stride_pixels: NonZeroUsize,
        src: &[T],
        src_stride_pixels: NonZeroUsize,
        horizontal_vectors: bool,
    ) {
        // SAFETY: cannot be non-zero
        let dest_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(dest_stride_pixels.get() * size_of::<T>()) };
        // SAFETY: cannot be non-zero
        let src_stride_bytes =
            unsafe { NonZeroUsize::new_unchecked(src_stride_pixels.get() * size_of::<T>()) };

        // SAFETY: SIMD variant is selected at initialization
        unsafe {
            (self.resize_fn)(
                self,
                dest.as_mut_ptr().cast(),
                dest_stride_bytes,
                src.as_ptr().cast(),
                src_stride_bytes,
                horizontal_vectors,
            );
        }
    }
}

pub(crate) type SimpleResizeFn = unsafe fn(
    resizer: &SimpleResize,
    dest: *mut u8,
    dest_stride_bytes: NonZeroUsize,
    src: *const u8,
    src_stride_bytes: NonZeroUsize,
    horizontal_vectors: bool,
);
