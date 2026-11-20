#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Context, Result, ensure};

use crate::{
    analysis::MVAnalysisData,
    fake::{block_data::FakeBlockData, plane_of_blocks::FakePlaneOfBlocks},
    mv::MotionVector,
    params::Subpel,
};
use semisafe::slice::get as semisafe_get;
#[cfg(test)]
use semisafe::slice::get_mut as semisafe_get_mut;

/// Decoded motion-vector pyramid reconstructed from serialized analysis data.
pub struct FakeGroupOfPlanes {
    validity: bool,
    planes: Vec<FakePlaneOfBlocks>,
}

impl FakeGroupOfPlanes {
    /// Reconstructs the block hierarchy described by [`MVAnalysisData`].
    #[must_use]
    #[inline]
    pub fn new(analysis_data: &MVAnalysisData) -> Self {
        let blk_x1 = analysis_data.blk_x;
        let blk_y1 = analysis_data.blk_y;
        let step_x = NonZeroUsize::new(
            analysis_data
                .blk_size_x
                .get()
                .saturating_sub(analysis_data.overlap_x),
        )
        .unwrap_or(NonZeroUsize::MIN);
        let step_y = NonZeroUsize::new(
            analysis_data
                .blk_size_y
                .get()
                .saturating_sub(analysis_data.overlap_y),
        )
        .unwrap_or(NonZeroUsize::MIN);
        let width_b = step_x
            .saturating_mul(blk_x1)
            .saturating_add(analysis_data.overlap_x);
        let height_b = step_y
            .saturating_mul(blk_y1)
            .saturating_add(analysis_data.overlap_y);

        let mut planes = Vec::with_capacity(analysis_data.level_count);
        planes.push(FakePlaneOfBlocks::new(
            analysis_data.blk_size_x,
            analysis_data.blk_size_y,
            analysis_data.pel,
            analysis_data.overlap_x,
            analysis_data.overlap_y,
            blk_x1,
            blk_y1,
        ));

        for i in 1..analysis_data.level_count {
            // Divided metadata can round a valid producer's coarsest grid to zero.
            let blk_x1 = NonZeroUsize::new(
                width_b
                    .get()
                    .checked_shr(i as u32)
                    .unwrap_or(0)
                    .saturating_sub(analysis_data.overlap_x)
                    / step_x.get(),
            )
            .unwrap_or(NonZeroUsize::MIN);
            let blk_y1 = NonZeroUsize::new(
                height_b
                    .get()
                    .checked_shr(i as u32)
                    .unwrap_or(0)
                    .saturating_sub(analysis_data.overlap_y)
                    / step_y.get(),
            )
            .unwrap_or(NonZeroUsize::MIN);
            planes.push(FakePlaneOfBlocks::new(
                analysis_data.blk_size_x,
                analysis_data.blk_size_y,
                Subpel::Full,
                analysis_data.overlap_x,
                analysis_data.overlap_y,
                blk_x1,
                blk_y1,
            ));
        }

        Self {
            validity: false,
            planes,
        }
    }

    /// Updates the stored block vectors from a packed `MVTools_vectors` payload.
    ///
    /// Returns an error and invalidates the stored vectors if the payload is incomplete
    /// or its declared sizes do not match the expected hierarchy.
    #[inline]
    pub fn update(&mut self, vectors_data: &[u8]) -> Result<()> {
        self.validity = false;
        let group_size = Self::read_size(vectors_data)?;
        let data = vectors_data
            .get(..group_size)
            .context("truncated motion-vector group")?;
        let validity = Self::get_validity(data)?;

        // Validate the whole expected hierarchy before modifying any stored blocks.
        let mut remaining = data
            .get(2 * size_of::<i32>()..)
            .context("truncated motion-vector group header")?;
        let mut chunks = Vec::with_capacity(self.planes.len());
        for (level, plane) in self.planes.iter().enumerate().rev() {
            let declared = Self::read_size(remaining)?;
            let expected = plane
                .blk_count
                .get()
                .checked_mul(size_of::<MotionVector>())
                .and_then(|n| n.checked_add(size_of::<i32>()))
                .context("motion-vector level size overflow")?;
            // Successful divide-extra output leaves the final level header zero.
            // Accept it only when the complete expected level ends the group.
            let size = if level == 0 && declared == 0 && remaining.len() == expected {
                expected
            } else {
                declared
            };
            ensure!(size >= expected, "incorrect motion-vector level size");
            ensure!(
                (size - size_of::<i32>()).is_multiple_of(size_of::<MotionVector>()),
                "misaligned motion-vector level size"
            );
            let chunk = remaining
                .get(..size)
                .context("truncated motion-vector level")?;
            chunks.push(
                chunk
                    .get(size_of::<i32>()..expected)
                    .context("truncated motion-vector level")?,
            );
            remaining = remaining
                .get(size..)
                .context("truncated motion-vector level")?;
        }

        for (plane, chunk) in self.planes.iter_mut().rev().zip(chunks) {
            plane.update(chunk);
        }
        self.validity = validity;
        Ok(())
    }

    /// Returns one decoded block from the requested pyramid level.
    #[must_use]
    #[inline]
    pub fn get_block(&self, level: usize, blk: usize) -> &FakeBlockData {
        semisafe_get(&self.planes, level).get_block(blk)
    }

    pub(crate) fn plane(&self, level: usize) -> &FakePlaneOfBlocks {
        semisafe_get(&self.planes, level)
    }

    #[cfg(test)]
    pub(crate) fn plane_mut(&mut self, level: usize) -> &mut FakePlaneOfBlocks {
        semisafe_get_mut(&mut self.planes, level)
    }

    #[cfg(test)]
    pub(crate) const fn set_validity(&mut self, validity: bool) {
        self.validity = validity;
    }

    fn get_validity(vectors_data: &[u8]) -> Result<bool> {
        let validity = i32::from_le_bytes(
            vectors_data
                .get(size_of::<i32>()..2 * size_of::<i32>())
                .context("truncated motion-vector group header")?
                .try_into()?,
        );
        Ok(validity > 0)
    }

    fn read_size(data: &[u8]) -> Result<usize> {
        let bytes = data
            .get(..size_of::<i32>())
            .context("truncated motion-vector size")?;
        let size = i32::from_le_bytes(bytes.try_into()?);
        usize::try_from(size).context("negative motion-vector size")
    }

    /// Returns whether the stored vectors are valid and below the scene-change thresholds.
    #[must_use]
    #[inline]
    pub fn is_usable(&self, thscd1: u64, thscd2: u64) -> bool {
        !self.is_scenechange(thscd1, thscd2) && self.is_valid()
    }

    fn is_scenechange(&self, thscd1: u64, thscd2: u64) -> bool {
        semisafe_get(&self.planes, 0).is_scenechange(thscd1, thscd2)
    }

    pub(crate) const fn is_valid(&self) -> bool {
        self.validity
    }
}
