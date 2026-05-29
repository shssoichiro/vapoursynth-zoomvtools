use anyhow::Result;

use crate::{analysis::MVAnalysisData, fake::group_of_planes::FakeGroupOfPlanes};

#[derive(Debug, Clone)]
pub struct SCDetection {
    thscd1: u64,
    thscd2: u64,
}

impl SCDetection {
    #[inline]
    pub fn new(
        vectors_data: MVAnalysisData,
        thscd1: Option<u64>,
        thscd2: Option<u64>,
    ) -> Result<Self> {
        let mut thscd1 = thscd1.unwrap_or(crate::params::MV_DEFAULT_SCD1);
        let mut thscd2 = thscd2.unwrap_or(crate::params::MV_DEFAULT_SCD2);
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "SCDetection")?;
        Ok(Self { thscd1, thscd2 })
    }

    #[must_use]
    #[inline]
    pub fn scene_change(&self, vectors: &FakeGroupOfPlanes) -> bool {
        !vectors.is_usable(self.thscd1, self.thscd2)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "allow in test files")]

    use std::num::{NonZeroU8, NonZeroUsize};

    use crate::{
        analysis::MVAnalysisData,
        fake::group_of_planes::FakeGroupOfPlanes,
        params::{MotionFlags, Subpel},
    };

    use super::SCDetection;

    fn analysis_data() -> MVAnalysisData {
        MVAnalysisData {
            blk_size_x: NonZeroUsize::new(8).unwrap(),
            blk_size_y: NonZeroUsize::new(8).unwrap(),
            pel: Subpel::Half,
            level_count: 1,
            delta_frame: 1,
            is_backward: false,
            motion_flags: MotionFlags::empty(),
            width: NonZeroUsize::new(16).unwrap(),
            height: NonZeroUsize::new(16).unwrap(),
            overlap_x: 0,
            overlap_y: 0,
            blk_x: NonZeroUsize::new(2).unwrap(),
            blk_y: NonZeroUsize::new(2).unwrap(),
            bits_per_sample: NonZeroU8::new(8).unwrap(),
            y_ratio_uv: NonZeroU8::new(1).unwrap(),
            x_ratio_uv: NonZeroU8::new(1).unwrap(),
            h_padding: 8,
            v_padding: 8,
        }
    }

    #[test]
    fn sc_detection_reports_no_scene_change_for_usable_vectors_without_vapoursynth_types() {
        let detector = SCDetection::new(analysis_data(), None, None).unwrap();
        let mut vectors = FakeGroupOfPlanes::new(&analysis_data());
        vectors.validity = true;

        assert!(!detector.scene_change(&vectors));
    }

    #[test]
    fn sc_detection_reports_scene_change_for_unusable_vectors_without_vapoursynth_types() {
        let detector = SCDetection::new(analysis_data(), None, None).unwrap();
        let mut vectors = FakeGroupOfPlanes::new(&analysis_data());
        vectors.validity = false;

        assert!(detector.scene_change(&vectors));
    }
}
