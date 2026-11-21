use std::num::NonZeroUsize;

use crate::{fake::block_data::FakeBlockData, mv::MotionVector, params::Subpel};
use semisafe::slice::get as semisafe_get;

pub(crate) struct FakePlaneOfBlocks {
    /// width in number of blocks
    pub(crate) blk_x: NonZeroUsize,
    /// height in number of blocks
    pub(crate) blk_y: NonZeroUsize,
    /// width of a block
    pub(crate) blk_size_x: NonZeroUsize,
    /// height of a block
    pub(crate) blk_size_y: NonZeroUsize,
    /// number of blocks in the plane (isn't this just `blk_x` * `blk_y`?)
    pub(crate) blk_count: NonZeroUsize,
    pub(crate) pel: Subpel,
    /// horizontal overlap of blocks
    pub(crate) overlap_x: usize,
    /// vertical overlap of blocks
    pub(crate) overlap_y: usize,
    pub(crate) blocks: Vec<FakeBlockData>,
}

impl FakePlaneOfBlocks {
    #[must_use]
    #[inline]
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

    pub(crate) fn update(&mut self, data: &[u8]) {
        // The writer stores repr(C) fields in native byte order, with no alignment guarantee.
        for (block, bytes) in self
            .blocks
            .iter_mut()
            .zip(data.as_chunks::<{ size_of::<MotionVector>() }>().0)
        {
            let (x, rest) = bytes.split_at(size_of::<i32>());
            let (y, sad) = rest.split_at(size_of::<i32>());
            block.update(MotionVector {
                x: i32::from_ne_bytes(x.try_into().expect("validated vector width")),
                y: i32::from_ne_bytes(y.try_into().expect("validated vector width")),
                sad: i64::from_ne_bytes(sad.try_into().expect("validated vector width")),
            });
        }
    }

    pub(crate) fn get_block(&self, blk: usize) -> &FakeBlockData {
        semisafe_get(&self.blocks, blk)
    }

    pub(crate) fn is_scenechange(&self, thscd1: u64, thscd2: u64) -> bool {
        let sum = self
            .blocks
            .iter()
            .filter(|blk| blk.vector.sad > thscd1 as i64)
            .count();
        sum > thscd2 as usize
    }
}
