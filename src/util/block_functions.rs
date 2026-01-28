//! Pre-selected block functions for optimized motion vector estimation.
//!
//! This module provides function pointer types and selection utilities that allow
//! block-size-specific implementations to be selected once at filter initialization,
//! avoiding runtime block size dispatching on every function call.

use std::num::NonZeroUsize;

use super::{Pixel, luma::luma_sum_sized, sad::get_sad_sized, satd::get_satd_sized};

/// Function pointer for luma_sum with block size baked in.
pub type LumaSumFn<T> = fn(src: &[T], src_pitch: NonZeroUsize) -> u64;

/// Function pointer for SAD (Sum of Absolute Differences) with block size baked in.
pub type SadFn<T> =
    fn(src: &[T], src_pitch: NonZeroUsize, ref_: &[T], ref_pitch: NonZeroUsize) -> u64;

/// Function pointer for SATD (Sum of Absolute Transformed Differences) with block size baked in.
pub type SatdFn<T> =
    fn(src: &[T], src_pitch: NonZeroUsize, ref_: &[T], ref_pitch: NonZeroUsize) -> u64;

/// Pre-selected block functions for a specific block size configuration.
///
/// This struct holds function pointers to block-size-specific implementations,
/// allowing direct calls without runtime block size dispatching.
pub struct BlockFunctions<T: Pixel> {
    /// Luma sum function for the configured luma block size.
    pub luma_sum: LumaSumFn<T>,
    /// SAD function for the configured luma block size.
    pub luma_sad: SadFn<T>,
    /// SAD function for the configured chroma block size.
    pub chroma_sad: SadFn<T>,
    /// SATD function for the configured luma block size.
    pub satd: SatdFn<T>,
}

/// Selects the appropriate luma_sum function for the given block size.
///
/// # Panics
/// Panics if the block size is not supported.
#[must_use]
pub fn select_luma_sum<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> LumaSumFn<T> {
    match (width.get(), height.get()) {
        (4, 4) => luma_sum_sized::<T, 4, 4>,
        (8, 4) => luma_sum_sized::<T, 8, 4>,
        (8, 8) => luma_sum_sized::<T, 8, 8>,
        (16, 2) => luma_sum_sized::<T, 16, 2>,
        (16, 8) => luma_sum_sized::<T, 16, 8>,
        (16, 16) => luma_sum_sized::<T, 16, 16>,
        (32, 16) => luma_sum_sized::<T, 32, 16>,
        (32, 32) => luma_sum_sized::<T, 32, 32>,
        (64, 32) => luma_sum_sized::<T, 64, 32>,
        (64, 64) => luma_sum_sized::<T, 64, 64>,
        (128, 64) => luma_sum_sized::<T, 128, 64>,
        (128, 128) => luma_sum_sized::<T, 128, 128>,
        _ => panic!("unsupported block size for luma_sum: {}x{}", width, height),
    }
}

/// Selects the appropriate SAD function for the given block size.
///
/// # Panics
/// Panics if the block size is not supported.
#[must_use]
pub fn select_sad<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> SadFn<T> {
    match (width.get(), height.get()) {
        (2, 2) => get_sad_sized::<T, 2, 2>,
        (2, 4) => get_sad_sized::<T, 2, 4>,
        (4, 2) => get_sad_sized::<T, 4, 2>,
        (4, 4) => get_sad_sized::<T, 4, 4>,
        (4, 8) => get_sad_sized::<T, 4, 8>,
        (8, 1) => get_sad_sized::<T, 8, 1>,
        (8, 2) => get_sad_sized::<T, 8, 2>,
        (8, 4) => get_sad_sized::<T, 8, 4>,
        (8, 8) => get_sad_sized::<T, 8, 8>,
        (8, 16) => get_sad_sized::<T, 8, 16>,
        (16, 1) => get_sad_sized::<T, 16, 1>,
        (16, 2) => get_sad_sized::<T, 16, 2>,
        (16, 4) => get_sad_sized::<T, 16, 4>,
        (16, 8) => get_sad_sized::<T, 16, 8>,
        (16, 16) => get_sad_sized::<T, 16, 16>,
        (16, 32) => get_sad_sized::<T, 16, 32>,
        (32, 8) => get_sad_sized::<T, 32, 8>,
        (32, 16) => get_sad_sized::<T, 32, 16>,
        (32, 32) => get_sad_sized::<T, 32, 32>,
        (32, 64) => get_sad_sized::<T, 32, 64>,
        (64, 16) => get_sad_sized::<T, 64, 16>,
        (64, 32) => get_sad_sized::<T, 64, 32>,
        (64, 64) => get_sad_sized::<T, 64, 64>,
        (64, 128) => get_sad_sized::<T, 64, 128>,
        (128, 32) => get_sad_sized::<T, 128, 32>,
        (128, 64) => get_sad_sized::<T, 128, 64>,
        (128, 128) => get_sad_sized::<T, 128, 128>,
        _ => panic!("unsupported block size for SAD: {}x{}", width, height),
    }
}

/// Selects the appropriate SATD function for the given block size.
///
/// # Panics
/// Panics if the block size is not supported.
#[must_use]
pub fn select_satd<T: Pixel>(width: NonZeroUsize, height: NonZeroUsize) -> SatdFn<T> {
    match (width.get(), height.get()) {
        (4, 4) => get_satd_sized::<T, 4, 4>,
        (8, 4) => get_satd_sized::<T, 8, 4>,
        (8, 8) => get_satd_sized::<T, 8, 8>,
        (16, 8) => get_satd_sized::<T, 16, 8>,
        (16, 16) => get_satd_sized::<T, 16, 16>,
        (32, 16) => get_satd_sized::<T, 32, 16>,
        (32, 32) => get_satd_sized::<T, 32, 32>,
        (64, 32) => get_satd_sized::<T, 64, 32>,
        (64, 64) => get_satd_sized::<T, 64, 64>,
        (128, 64) => get_satd_sized::<T, 128, 64>,
        (128, 128) => get_satd_sized::<T, 128, 128>,
        _ => panic!("unsupported block size for SATD: {}x{}", width, height),
    }
}

/// Creates a `BlockFunctions` struct with pre-selected functions for the given block sizes.
///
/// # Arguments
/// * `blk_size_x` - Width of luma blocks
/// * `blk_size_y` - Height of luma blocks
/// * `chroma_blk_x` - Width of chroma blocks (typically `blk_size_x / x_ratio_uv`)
/// * `chroma_blk_y` - Height of chroma blocks (typically `blk_size_y / y_ratio_uv`)
///
/// # Panics
/// Panics if any of the block sizes are not supported by the respective functions.
#[must_use]
pub fn select_block_functions<T: Pixel>(
    blk_size_x: NonZeroUsize,
    blk_size_y: NonZeroUsize,
    chroma_blk_x: NonZeroUsize,
    chroma_blk_y: NonZeroUsize,
) -> BlockFunctions<T> {
    BlockFunctions {
        luma_sum: select_luma_sum(blk_size_x, blk_size_y),
        luma_sad: select_sad(blk_size_x, blk_size_y),
        chroma_sad: select_sad(chroma_blk_x, chroma_blk_y),
        satd: select_satd(blk_size_x, blk_size_y),
    }
}
