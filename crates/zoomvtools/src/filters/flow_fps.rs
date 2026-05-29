use anyhow::{Result, ensure};

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    frame::{FramePlanesMut, FrameView, PlaneSizeTuple},
    video::VideoInfo,
};

use super::flow_inter::{FlowInterExtraVectors, FlowInterpolationBase, FlowInterpolationMode};

#[derive(Debug, Clone, Copy)]
pub struct FlowFPSOptions {
    pub mask_mode: u8,
    pub ml: f64,
}

pub struct FlowFPS {
    base: FlowInterpolationBase,
    mask_mode: u8,
}

impl FlowFPS {
    #[inline]
    pub fn new(
        info: VideoInfo,
        backward_data: MVAnalysisData,
        forward_data: MVAnalysisData,
        options: FlowFPSOptions,
    ) -> Result<Self> {
        ensure!(
            (0..=2).contains(&options.mask_mode),
            "FlowFPS: mask must be 0, 1, or 2."
        );
        ensure!(options.ml > 0.0, "FlowFPS: ml must be greater than 0.");

        Ok(Self {
            base: FlowInterpolationBase::new(
                info,
                backward_data,
                forward_data,
                options.ml,
                "FlowFPS",
            )?,
            mask_mode: options.mask_mode,
        })
    }

    #[must_use]
    #[inline]
    pub fn vectors_are_usable(
        &self,
        backward: &FakeGroupOfPlanes,
        forward: &FakeGroupOfPlanes,
        thscd1: u64,
        thscd2: u64,
    ) -> bool {
        self.base
            .vectors_are_usable(backward, forward, thscd1, thscd2)
    }

    #[inline]
    pub fn render_frame<T: crate::util::Pixel>(
        &self,
        backward: &FrameView<'_, T>,
        forward: &FrameView<'_, T>,
        output: &mut FramePlanesMut<'_, T>,
        output_pitch: PlaneSizeTuple,
        backward_vectors: &FakeGroupOfPlanes,
        forward_vectors: &FakeGroupOfPlanes,
        extra_vectors: Option<FlowInterExtraVectors<'_>>,
        time256: i32,
    ) -> Result<()> {
        ensure!(
            self.mask_mode == 2 || extra_vectors.is_none(),
            "FlowFPS: extra vectors require mask mode 2."
        );

        let mode = match (self.mask_mode, extra_vectors.is_some()) {
            (0, _) => FlowInterpolationMode::Simple,
            (1, _) => FlowInterpolationMode::Regular,
            (2, true) => FlowInterpolationMode::Extra,
            (2, false) => FlowInterpolationMode::Simple,
            _ => unreachable!("mask_mode validated in constructor"),
        };

        self.base.render_frame(
            mode,
            time256,
            backward,
            forward,
            output,
            output_pitch,
            backward_vectors,
            forward_vectors,
            extra_vectors,
        )
    }

    #[inline]
    pub fn blend_frame<T: crate::util::Pixel>(
        &self,
        current: &FrameView<'_, T>,
        future: &FrameView<'_, T>,
        output: &mut FramePlanesMut<'_, T>,
        output_pitch: PlaneSizeTuple,
        time256: i32,
    ) -> Result<()> {
        self.base
            .blend_frame(time256, current, future, output, output_pitch)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "allow in test files")]

    use std::num::{NonZeroU8, NonZeroUsize};

    use crate::{
        analysis::MVAnalysisData,
        fake::group_of_planes::FakeGroupOfPlanes,
        frame::{FramePlanes, FramePlanesMut, FrameView, PlaneRef, PlaneSizeTuple},
        mv::MotionVector,
        params::{MotionFlags, Subpel},
        video::{ColorFamily, Resolution, SampleType, VideoFormat, VideoInfo},
    };

    use super::{FlowFPS, FlowFPSOptions};
    use crate::filters::flow_inter::FlowInterExtraVectors;

    fn gray8_info(width: usize, height: usize) -> VideoInfo {
        VideoInfo {
            format: VideoFormat {
                color_family: ColorFamily::Gray,
                sample_type: SampleType::Integer,
                bits_per_sample: NonZeroU8::new(8).unwrap(),
                bytes_per_sample: NonZeroU8::new(1).unwrap(),
                sub_sampling_w: 0,
                sub_sampling_h: 0,
            },
            resolution: Resolution { width, height },
            num_frames: 20,
        }
    }

    fn analysis_data() -> MVAnalysisData {
        MVAnalysisData {
            blk_size_x: NonZeroUsize::new(1).unwrap(),
            blk_size_y: NonZeroUsize::new(1).unwrap(),
            pel: Subpel::Full,
            level_count: 1,
            delta_frame: 1,
            is_backward: true,
            motion_flags: MotionFlags::empty(),
            width: NonZeroUsize::new(2).unwrap(),
            height: NonZeroUsize::new(1).unwrap(),
            overlap_x: 0,
            overlap_y: 0,
            blk_x: NonZeroUsize::new(2).unwrap(),
            blk_y: NonZeroUsize::new(1).unwrap(),
            bits_per_sample: NonZeroU8::new(8).unwrap(),
            y_ratio_uv: NonZeroU8::new(1).unwrap(),
            x_ratio_uv: NonZeroU8::new(1).unwrap(),
            h_padding: 1,
            v_padding: 0,
        }
    }

    fn gray_view<'a>(plane: &'a [u8], stride: usize) -> FrameView<'a, u8> {
        FrameView::new(
            FramePlanes::new([Some(PlaneRef::new(plane)), None, None]),
            plane_sizes(stride),
        )
    }

    fn plane_sizes(stride: usize) -> PlaneSizeTuple {
        (NonZeroUsize::new(stride).unwrap(), None, None)
    }

    fn fake_vectors(vectors: [MotionVector; 2]) -> FakeGroupOfPlanes {
        let mut fake_gop = FakeGroupOfPlanes::new(&analysis_data());
        let plane = fake_gop.planes.first_mut().expect("expected luma plane");
        for (block, vector) in plane.blocks.iter_mut().zip(vectors) {
            block.vector = vector;
        }
        fake_gop.validity = true;
        fake_gop
    }

    #[test]
    fn flow_fps_render_frame_rejects_extra_vectors_when_mask_mode_is_regular() {
        let mut forward_data = analysis_data();
        forward_data.is_backward = false;
        let flow_fps = FlowFPS::new(
            gray8_info(2, 1),
            analysis_data(),
            forward_data,
            FlowFPSOptions {
                mask_mode: 1,
                ml: 100.0,
            },
        )
        .unwrap();
        let backward_view = gray_view(&[99, 20, 20], 3);
        let forward_view = gray_view(&[77, 10, 10], 3);
        let mut output_plane = [0u8; 2];
        let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);
        let backward_vectors = fake_vectors([
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ]);
        let forward_vectors = fake_vectors([
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ]);
        let extra_vectors = FlowInterExtraVectors {
            backward: &backward_vectors,
            forward: &forward_vectors,
        };

        let err = flow_fps
            .render_frame(
                &backward_view,
                &forward_view,
                &mut output,
                plane_sizes(2),
                &backward_vectors,
                &forward_vectors,
                Some(extra_vectors),
                128,
            )
            .unwrap_err()
            .to_string();

        assert_eq!(err, "FlowFPS: extra vectors require mask mode 2.");
    }

    #[test]
    fn flow_fps_render_frame_mask_mode_two_without_extra_vectors_still_renders() {
        let mut forward_data = analysis_data();
        forward_data.is_backward = false;
        let flow_fps = FlowFPS::new(
            gray8_info(2, 1),
            analysis_data(),
            forward_data,
            FlowFPSOptions {
                mask_mode: 2,
                ml: 100.0,
            },
        )
        .unwrap();
        let backward_view = gray_view(&[99, 20, 20], 3);
        let forward_view = gray_view(&[77, 10, 10], 3);
        let mut output_plane = [0u8; 2];
        let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);
        let backward_vectors = fake_vectors([
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ]);
        let forward_vectors = fake_vectors([
            MotionVector { x: 0, y: 0, sad: 0 },
            MotionVector { x: 0, y: 0, sad: 0 },
        ]);

        flow_fps
            .render_frame(
                &backward_view,
                &forward_view,
                &mut output,
                plane_sizes(2),
                &backward_vectors,
                &forward_vectors,
                None,
                128,
            )
            .unwrap();

        assert_eq!(output_plane, [15, 15]);
    }

    #[test]
    fn flow_fps_blend_frame_matches_time_weighted_average() {
        let mut forward_data = analysis_data();
        forward_data.is_backward = false;
        let flow_fps = FlowFPS::new(
            gray8_info(2, 1),
            analysis_data(),
            forward_data,
            FlowFPSOptions {
                mask_mode: 0,
                ml: 100.0,
            },
        )
        .unwrap();
        let current = gray_view(&[10, 30], 2);
        let future = gray_view(&[50, 70], 2);
        let mut output_plane = [0u8; 2];
        let mut output = FramePlanesMut::new([Some(&mut output_plane), None, None]);

        flow_fps
            .blend_frame(&current, &future, &mut output, plane_sizes(2), 128)
            .unwrap();

        assert_eq!(output_plane, [30, 50]);
    }
}
