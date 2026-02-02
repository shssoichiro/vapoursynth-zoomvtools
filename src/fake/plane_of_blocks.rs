use std::num::NonZeroUsize;

use crate::{fake::block_data::FakeBlockData, mv::MotionVector, params::Subpel};

pub struct FakePlaneOfBlocks {
    /// width in number of blocks
    pub blk_x: NonZeroUsize,
    /// height in number of blocks
    pub blk_y: NonZeroUsize,
    /// width of a block
    pub blk_size_x: NonZeroUsize,
    /// height of a block
    pub blk_size_y: NonZeroUsize,
    /// number of blocks in the plane (isn't this just `blk_x` * `blk_y`?)
    pub blk_count: NonZeroUsize,
    pub pel: Subpel,
    /// horizontal overlap of blocks
    pub overlap_x: usize,
    /// vertical overlap of blocks
    pub overlap_y: usize,
    pub blocks: Vec<FakeBlockData>,
}

impl FakePlaneOfBlocks {
    pub fn new(
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        pel: Subpel,
        overlap_x: usize,
        overlap_y: usize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
    ) -> Self {
        let blk_count = blk_x.saturating_mul(blk_y);
        let mut blocks = Vec::with_capacity(blk_count.get());
        for j in 0..blk_y.get() {
            for i in 0..blk_x.get() {
                let block = FakeBlockData {
                    x: (i * (blk_size_x.get() - overlap_x)) as _,
                    y: (j * (blk_size_y.get() - overlap_y)) as _,
                    vector: MotionVector::zero(),
                };
                blocks.push(block);
            }
        }

        FakePlaneOfBlocks {
            blk_x,
            blk_y,
            blk_size_x,
            blk_size_y,
            blk_count,
            pel,
            overlap_x,
            overlap_y,
            blocks,
        }
    }
}
