use std::{
    cmp::{max, min},
    num::NonZeroUsize,
};

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, FormatID, PresetFormat, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::Filter,
    prelude::Property,
    video_info::{Resolution, VideoInfo},
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    mv::MotionVector,
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MaskKind, Subpel},
    resize::SimpleResize,
    util::{plane_with_padding, plane_with_padding_mut, planes_with_padding_mut_2, vs_bitblt},
};
use safefma::Fma;
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;
use semisafe::slice::split_at_mut as semisafe_split_at_mut;

pub struct Mask<'core> {
    /// Input clip
    node: Node<'core>,
    info: VideoInfo<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    gamma: f32,
    kind: MaskKind,
    time256: i32,
    scene_change_value: i32,
    thscd1: u64,
    thscd2: u64,
    mask_norm_factor: f32,
    mask_norm_factor2: f32,
    half_gamma: f32,
    width: NonZeroUsize,
    width_uv: NonZeroUsize,
    height: NonZeroUsize,
    height_uv: NonZeroUsize,
    width_b: NonZeroUsize,
    width_b_uv: NonZeroUsize,
    height_b: NonZeroUsize,
    height_b_uv: NonZeroUsize,
    upsizer: SimpleResize,
    upsizer_uv: SimpleResize,
}

impl<'core> Mask<'core> {
    pub fn new(
        core: CoreRef<'core>,
        clip: Node<'core>,
        vectors: Node<'core>,
        ml: Option<f64>,
        gamma: Option<f64>,
        kind: Option<i64>,
        time: Option<f64>,
        ysc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let ml = ml.unwrap_or(100.0) as f32;
        let gamma = gamma.unwrap_or(1.0) as f32;
        let kind = match kind {
            Some(kind) => MaskKind::try_from(kind)?,
            None => MaskKind::default(),
        };
        let time = time.unwrap_or(100.0);
        let scene_change_value = ysc.unwrap_or(0) as i32;
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |scd| scd as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |scd| scd as u64);

        ensure!(gamma >= 0.0, "Mask: gamma must not be negative.");
        ensure!(
            (0.0..=100.0).contains(&time),
            "Mask: time must be between 0.0 and 100.0 (inclusive)."
        );
        ensure!(
            (0..=255).contains(&scene_change_value),
            "Mask: ysc must be between 0 and 255 (inclusive)."
        );

        let vectors_data = crate::filters::mv_analyse::read_mv_analysis_data_from_vector_clip(
            &vectors, "Mask", "vectors",
        )?;
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "Mask")?;

        let mask_norm_factor = 1.0 / ml;
        let mask_norm_factor2 = mask_norm_factor.powi(2);
        let half_gamma = gamma * 0.5;

        let x_ratio_uv = vectors_data.x_ratio_uv.get() as usize;
        let y_ratio_uv = vectors_data.y_ratio_uv.get() as usize;
        let width = vectors_data.width;
        // SAFETY: chroma size can't be 0
        let width_uv = unsafe { NonZeroUsize::new_unchecked(width.get() / x_ratio_uv) };
        let height = vectors_data.height;
        // SAFETY: chroma size can't be 0
        let height_uv = unsafe { NonZeroUsize::new_unchecked(height.get() / y_ratio_uv) };
        let overlap_x = vectors_data.overlap_x;
        let overlap_y = vectors_data.overlap_y;
        let blk_x = vectors_data.blk_x;
        let blk_y = vectors_data.blk_y;
        let blk_size_x = vectors_data.blk_size_x;
        let blk_size_y = vectors_data.blk_size_y;
        // SAFETY: cannot be zero
        let width_b = unsafe {
            NonZeroUsize::new_unchecked(blk_x.get() * (blk_size_x.get() - overlap_x) + overlap_x)
        };
        // SAFETY: cannot be zero
        let width_b_uv = unsafe { NonZeroUsize::new_unchecked(width_b.get() / x_ratio_uv) };
        // SAFETY: cannot be zero
        let height_b = unsafe {
            NonZeroUsize::new_unchecked(blk_y.get() * (blk_size_y.get() - overlap_y) + overlap_y)
        };
        // SAFETY: cannot be zero
        let height_b_uv = unsafe { NonZeroUsize::new_unchecked(height_b.get() / y_ratio_uv) };

        let mut info = clip.info();
        if info.format.bits_per_sample() > 8
            || info.format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&info.format.color_family())
            || info.format.sub_sampling_w() > 1
            || info.format.sub_sampling_h() > 1
        {
            bail!(
                "Mask: input clip must be GRAY8, YUV420P8, YUV422P8, YUV440P8, or YUV444P8, with \
                 constant dimensions."
            );
        }

        if info.format.color_family() == ColorFamily::Gray {
            info.format = core
                .get_format(FormatID::from(PresetFormat::YUV444P8))
                .expect("format specified by const should exist");
        }

        // mask fn currently only supports 8-bit input
        let upsizer = SimpleResize::new(
            width_b,
            height_b,
            vectors_data.blk_x,
            vectors_data.blk_y,
            vectors_data.width,
            vectors_data.height,
            vectors_data.pel,
        );
        let upsizer_uv = SimpleResize::new(
            width_b_uv,
            height_b_uv,
            vectors_data.blk_x,
            vectors_data.blk_y,
            width_uv,
            height_uv,
            vectors_data.pel,
        );

        let time256 = (time * 256.0 / 100.0) as i32;

        Ok(Self {
            node: clip,
            info,
            vectors,
            vectors_data,
            gamma,
            kind,
            time256,
            scene_change_value,
            thscd1,
            thscd2,
            mask_norm_factor,
            mask_norm_factor2,
            half_gamma,
            width,
            width_uv,
            height,
            height_uv,
            width_b,
            width_b_uv,
            height_b,
            height_b_uv,
            upsizer,
            upsizer_uv,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_mask::get_frame_internal")
    )]
    fn get_frame_internal(
        &self,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .node
            .get_frame_filter(context, n)
            .expect("frame should exist");
        // SAFETY: we populate the frame contents before returning the frame
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(
                core,
                Some(&src),
                self.info.format,
                match self.info.resolution {
                    Property::Constant(res) => res,
                    Property::Variable => bail!("variable resolution not supported"),
                },
            )
        };

        // Note that this filter ALWAYS has 3 planes.
        // SAFETY: strides cannot be zero
        let src_stride_bytes = unsafe { NonZeroUsize::new_unchecked(src.stride(0)) };
        // SAFETY: strides cannot be zero
        let dest_strides_bytes = unsafe {
            (
                NonZeroUsize::new_unchecked(dest.stride(0)),
                NonZeroUsize::new_unchecked(dest.stride(1)),
                NonZeroUsize::new_unchecked(dest.stride(2)),
            )
        };

        let dest_strides_pixels = (
            dest_strides_bytes.0,
            dest_strides_bytes.1,
            dest_strides_bytes.2,
        );
        let src_stride_pixels = src_stride_bytes;

        let mvs = self
            .vectors
            .get_frame_filter(context, n)
            .expect("vectors should exist");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        let mv_props = mvs.props();
        fake_gop.update(mv_props.get_data(PROP_VECTORS)?)?;
        drop(mvs);

        let kind = self.kind;
        let width = self.vectors_data.width;
        let height = self.vectors_data.height;
        let width_uv = self.width_uv;
        let height_uv = self.height_uv;
        let scene_change_value = self.scene_change_value;

        if fake_gop.is_usable(self.thscd1, self.thscd2) {
            let blk_x = self.vectors_data.blk_x;
            let blk_y = self.vectors_data.blk_y;
            let blk_count = blk_x.saturating_mul(blk_y);
            let mask_norm_factor = self.mask_norm_factor;
            let mask_norm_factor2 = self.mask_norm_factor2;
            let gamma = self.gamma;
            let half_gamma = self.half_gamma;
            let pel = self.vectors_data.pel;
            let blk_size_x = self.vectors_data.blk_size_x;
            let blk_size_y = self.vectors_data.blk_size_y;
            let overlap_x = self.vectors_data.overlap_x;
            let overlap_y = self.vectors_data.overlap_y;
            let width_b = self.width_b;
            let height_b = self.height_b;
            let width_b_uv = self.width_b_uv;
            let height_b_uv = self.height_b_uv;
            let upsizer = &self.upsizer;
            let upsizer_uv = &self.upsizer_uv;
            let time256 = self.time256;

            let (small_mask, small_mask_v) = match kind {
                MaskKind::VectorLength => {
                    let mut small_mask = Vec::with_capacity(blk_count.get());
                    for j in 0..blk_count.get() {
                        let vector = fake_gop.get_block(0, j).vector;
                        small_mask.push(self.vector_length(
                            vector,
                            pel,
                            mask_norm_factor2,
                            half_gamma,
                        ));
                    }
                    (small_mask, None)
                }
                MaskKind::SadMask => (
                    self.make_sad_mask(
                        &fake_gop,
                        blk_x,
                        blk_y,
                        4.0 * mask_norm_factor as f64
                            / (blk_size_x.get() * blk_size_y.get()) as f64,
                        gamma as f64,
                        pel,
                        blk_x,
                        time256,
                        blk_size_x.get() - overlap_x,
                        blk_size_y.get() - overlap_y,
                        // Mask function currently only supports 8-bit input
                        8,
                    ),
                    None,
                ),
                MaskKind::OcclusionMask => (
                    self.make_vector_occlusion_mask(
                        &fake_gop,
                        self.vectors_data.is_backward,
                        blk_x,
                        blk_y,
                        1.0 / mask_norm_factor as f64,
                        gamma as f64,
                        pel,
                        blk_x,
                        time256,
                        blk_size_x.get() - overlap_x,
                        blk_size_y.get() - overlap_y,
                    ),
                    None,
                ),
                MaskKind::HorizontalMotion => {
                    let mut small_mask = Vec::with_capacity(blk_count.get());
                    for j in 0..blk_count.get() {
                        let vector = fake_gop.get_block(0, j).vector;
                        small_mask.push(
                            ((vector.x as f32 * mask_norm_factor).fma(100.0, 128.0) as i32)
                                .clamp(0, 255) as u8,
                        );
                    }
                    (small_mask, None)
                }
                MaskKind::VerticalMotion => {
                    let mut small_mask = Vec::with_capacity(blk_count.get());
                    for j in 0..blk_count.get() {
                        let vector = fake_gop.get_block(0, j).vector;
                        small_mask.push(
                            ((vector.y as f32 * mask_norm_factor).fma(100.0, 128.0) as i32)
                                .clamp(0, 255) as u8,
                        );
                    }
                    (small_mask, None)
                }
                MaskKind::MotionColormap => {
                    // vector x mask in U, y mask in V
                    let mut small_mask = Vec::with_capacity(blk_count.get());
                    let mut small_mask_v = Vec::with_capacity(blk_count.get());
                    for j in 0..blk_count.get() {
                        let vector = fake_gop.get_block(0, j).vector;
                        small_mask.push(
                            ((vector.x as f32 * mask_norm_factor).fma(100.0, 128.0) as i32)
                                .clamp(0, 255) as u8,
                        );
                        small_mask_v.push(
                            ((vector.y as f32 * mask_norm_factor).fma(100.0, 128.0) as i32)
                                .clamp(0, 255) as u8,
                        );
                    }
                    (small_mask, Some(small_mask_v))
                }
            };

            if kind == MaskKind::MotionColormap {
                // do not change luma for kind=5
                let len = src_stride_pixels.get() * height.get();
                let dest = semisafe_get_mut(plane_with_padding_mut::<u8>(&mut dest, 0)?, ..len);
                let src = semisafe_get(plane_with_padding::<u8>(&src, 0)?, ..len);
                dest.copy_from_slice(src);
            } else {
                let dest = plane_with_padding_mut::<u8>(&mut dest, 0)?;
                upsizer.resize_u8(dest, dest_strides_pixels.0, &small_mask, blk_x, false);
                if width > width_b {
                    for h in 0..height.get() {
                        for w in width_b.get()..width.get() {
                            let val = *semisafe_get(
                                dest,
                                h * dest_strides_pixels.0.get() + width_b.get() - 1,
                            );
                            let target =
                                semisafe_get_mut(dest, h * dest_strides_pixels.0.get() + w);
                            *target = val;
                        }
                    }
                }
                if height > height_b {
                    let (before, target) =
                        semisafe_split_at_mut(dest, height_b.get() * dest_strides_pixels.0.get());
                    let src = semisafe_get(
                        before,
                        ((height_b.get() - 1) * dest_strides_pixels.0.get())..,
                    );
                    vs_bitblt(
                        target,
                        dest_strides_pixels.0,
                        src,
                        dest_strides_pixels.0,
                        width,
                        // SAFETY: checked by `if` condition
                        unsafe { NonZeroUsize::new_unchecked(height.get() - height_b.get()) },
                    );
                }
            }

            // chroma
            // SAFETY: planes 1 and 2 are distinct indices; VapourSynth allocates each
            // plane separately, so the returned slices are non-overlapping.
            let (dest1, dest2) = unsafe { planes_with_padding_mut_2::<u8>(&mut dest, 1, 2)? };
            upsizer_uv.resize_u8(dest1, dest_strides_pixels.1, &small_mask, blk_x, false);

            if kind == MaskKind::MotionColormap {
                upsizer_uv.resize_u8(
                    dest2,
                    dest_strides_pixels.2,
                    small_mask_v
                        .as_ref()
                        .expect("should exist for colormap mask"),
                    blk_x,
                    false,
                );
            } else {
                let len = height_uv.get() * dest_strides_pixels.1.get();
                let dest2 = semisafe_get_mut(dest2, ..len);
                let dest1 = semisafe_get(dest1, ..len);
                dest2.copy_from_slice(dest1);
            }

            if width_uv > width_b_uv {
                for h in 0..height_uv.get() {
                    for w in width_b_uv.get()..width_uv.get() {
                        let val = *semisafe_get(
                            dest1,
                            h * dest_strides_pixels.1.get() + width_b_uv.get() - 1,
                        );
                        let target = semisafe_get_mut(dest1, h * dest_strides_pixels.1.get() + w);
                        *target = val;

                        let val = *semisafe_get(
                            dest2,
                            h * dest_strides_pixels.2.get() + width_b_uv.get() - 1,
                        );
                        let target = semisafe_get_mut(dest2, h * dest_strides_pixels.2.get() + w);
                        *target = val;
                    }
                }
            }
            if height_uv > height_b_uv {
                let (before, target) =
                    semisafe_split_at_mut(dest1, height_b_uv.get() * dest_strides_pixels.1.get());
                let src = semisafe_get(
                    before,
                    ((height_b_uv.get() - 1) * dest_strides_pixels.1.get())..,
                );
                vs_bitblt(
                    target,
                    dest_strides_pixels.1,
                    src,
                    dest_strides_pixels.1,
                    width_uv,
                    // SAFETY: checked by `if` condition
                    unsafe { NonZeroUsize::new_unchecked(height_uv.get() - height_b_uv.get()) },
                );

                let (before, target) =
                    semisafe_split_at_mut(dest2, height_b_uv.get() * dest_strides_pixels.2.get());
                let src = semisafe_get(
                    before,
                    ((height_b_uv.get() - 1) * dest_strides_pixels.2.get())..,
                );
                vs_bitblt(
                    target,
                    dest_strides_pixels.2,
                    src,
                    dest_strides_pixels.2,
                    width_uv,
                    // SAFETY: checked by `if` condition
                    unsafe { NonZeroUsize::new_unchecked(height_uv.get() - height_b_uv.get()) },
                );
            }
        } else {
            if kind == MaskKind::MotionColormap {
                let dest = plane_with_padding_mut::<u8>(&mut dest, 0)?;
                let src = plane_with_padding::<u8>(&src, 0)?;
                let len = height.get() * src_stride_pixels.get();
                let dest = semisafe_get_mut(dest, ..len);
                let src = semisafe_get(src, ..len);
                dest.copy_from_slice(src);
            } else {
                let dest = plane_with_padding_mut::<u8>(&mut dest, 0)?;
                let len = height.get() * dest_strides_pixels.0.get();
                let dest = semisafe_get_mut(dest, ..len);
                dest.fill(scene_change_value as u8);
            }

            let len = height_uv.get() * dest_strides_pixels.1.get();
            let dest1 = plane_with_padding_mut::<u8>(&mut dest, 1)?;
            let dest1 = semisafe_get_mut(dest1, ..len);
            dest1.fill(scene_change_value as u8);

            let len = height_uv.get() * dest_strides_pixels.2.get();
            let dest2 = plane_with_padding_mut::<u8>(&mut dest, 2)?;
            let dest2 = semisafe_get_mut(dest2, ..len);
            dest2.fill(scene_change_value as u8);
        }

        Ok(dest.into())
    }

    fn vector_length(
        &self,
        vector: MotionVector,
        pel: Subpel,
        mask_norm_factor2: f32,
        half_gamma: f32,
    ) -> u8 {
        let norm_e = (vector.x.pow(2) + vector.y.pow(2)) as f64 / (pel as u32).pow(2) as f64;
        let l = 255.0 * (norm_e * mask_norm_factor2 as f64).powf(half_gamma as f64);
        if l > 255.0 { 255u8 } else { l as u8 }
    }

    fn make_sad_mask(
        &self,
        fake_gop: &FakeGroupOfPlanes,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        sad_norm_factor: f64,
        gamma: f64,
        pel: Subpel,
        mask_pitch: NonZeroUsize,
        time256: i32,
        blk_step_x: usize,
        blk_step_y: usize,
        bits_per_sample: u8,
    ) -> Vec<u8> {
        // Make approximate SAD mask at intermediate time
        let mut mask = vec![0; blk_y.get() * mask_pitch.get()];

        let pel = pel as i32;
        let time4096_x = (256 - time256) * 16 / (blk_step_x as i32 * pel);
        let time4096_y = (256 - time256) * 16 / (blk_step_y as i32 * pel);

        for by in 0..blk_y.get() {
            for bx in 0..blk_x.get() {
                let i = bx + by * blk_x.get();
                let block = fake_gop.get_block(0, i);
                let vx = block.vector.x;
                let vy = block.vector.y;
                let mut bxi = bx as i32 - vx * time4096_x / 4096;
                let mut byi = by as i32 - vy * time4096_y / 4096;
                if bxi < 0 || bxi >= blk_x.get() as i32 || byi < 0 || byi >= blk_y.get() as i32 {
                    bxi = bx as i32;
                    byi = by as i32;
                }

                let i1 = bxi as usize + byi as usize * blk_x.get();
                let sad = fake_gop.get_block(0, i1).vector.sad >> (bits_per_sample - 8);
                *semisafe_get_mut(&mut mask, bx + by * mask_pitch.get()) =
                    byte_norm(sad, sad_norm_factor, gamma);
            }
        }

        mask
    }

    fn make_vector_occlusion_mask(
        &self,
        fake_gop: &FakeGroupOfPlanes,
        is_backward: bool,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        mask_norm_divider: f64,
        gamma: f64,
        pel: Subpel,
        mask_pitch: NonZeroUsize,
        time256: i32,
        blk_step_x: usize,
        blk_step_y: usize,
    ) -> Vec<u8> {
        let mut mask = vec![0; blk_y.get() * mask_pitch.get()];

        let pel = pel as i32;
        let time4096_x = time256 * 16 / (blk_step_x as i32 * pel);
        let time4096_y = time256 * 16 / (blk_step_y as i32 * pel);
        let occ_norm_x = 80.0 / (mask_norm_divider * blk_step_x as f64 * pel as f64);
        let occ_norm_y = 80.0 / (mask_norm_divider * blk_step_y as f64 * pel as f64);

        for by in 0..blk_y.get() {
            for bx in 0..blk_x.get() {
                let i = bx + by * blk_x.get();
                let block = fake_gop.get_block(0, i);
                let vx = block.vector.x;
                let vy = block.vector.y;

                if bx < blk_x.get() - 1 {
                    // right neighbor
                    let i1 = i + 1;
                    let block1 = fake_gop.get_block(0, i1);
                    let vx1 = block1.vector.x;
                    if vx1 < vx {
                        let occlusion = vx - vx1;
                        let min_b = if is_backward {
                            max(0, bx as i32 + 1 - occlusion * time4096_x / 4096) as usize
                        } else {
                            bx
                        };
                        let max_b = if is_backward {
                            bx + 1
                        } else {
                            min(
                                bx as i32 + 1 - occlusion * time4096_x / 4096,
                                blk_x.get() as i32 - 1,
                            ) as usize
                        };
                        for bxi in min_b..=max_b {
                            let mask_ptr = semisafe_get_mut(&mut mask, bxi + by * mask_pitch.get());
                            byte_occ_mask(mask_ptr, occlusion, occ_norm_x, gamma);
                        }
                    }
                }

                if by < blk_y.get() - 1 {
                    // bottom neighbor
                    let i1 = i + blk_x.get();
                    let block1 = fake_gop.get_block(0, i1);
                    let vy1 = block1.vector.y;
                    if vy1 < vy {
                        let occlusion = vy - vy1;
                        let min_b = if is_backward {
                            max(0, by as i32 + 1 - occlusion * time4096_y / 4096) as usize
                        } else {
                            by
                        };
                        let max_b = if is_backward {
                            by + 1
                        } else {
                            min(
                                by as i32 + 1 - occlusion * time4096_y / 4096,
                                blk_y.get() as i32 - 1,
                            ) as usize
                        };
                        for byi in min_b..=max_b {
                            let mask_ptr = semisafe_get_mut(&mut mask, bx + byi * mask_pitch.get());
                            byte_occ_mask(mask_ptr, occlusion, occ_norm_y, gamma);
                        }
                    }
                }
            }
        }

        mask
    }
}

fn byte_occ_mask(mask_ptr: &mut u8, occlusion: i32, occ_norm: f64, gamma: f64) {
    if gamma == 1.0 {
        *mask_ptr = max(
            *mask_ptr,
            ((255.0 * occlusion as f64 * occ_norm) as i32).clamp(0, 255) as u8,
        ) as u8;
    } else {
        *mask_ptr = max(
            *mask_ptr,
            ((255.0 * (occlusion as f64 * occ_norm).powf(gamma)) as i32).clamp(0, 255) as u8,
        ) as u8;
    }
}

fn byte_norm(sad: i64, sad_norm_factor: f64, gamma: f64) -> u8 {
    let l = 255.0 * (sad as f64 * sad_norm_factor).powf(gamma);
    if l > 255.0 { 255 } else { l as u8 }
}

impl<'core> Filter<'core> for Mask<'core> {
    fn video_info(
        &self,
        _api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        let mut info = self.node.info();
        info.resolution = Property::Constant(Resolution {
            width: self.width.get(),
            height: self.height.get(),
        });
        if info.format.color_family() == ColorFamily::Gray {
            info.format = core
                .get_format(FormatID::from(PresetFormat::YUV444P8))
                .expect("format specified by const should exist");
        }
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<Option<vapoursynth::prelude::FrameRef<'core>>, anyhow::Error> {
        self.node.request_frame_filter(context, n);
        self.vectors.request_frame_filter(context, n);
        Ok(None)
    }

    fn get_frame(
        &self,
        _api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<vapoursynth::prelude::FrameRef<'core>, anyhow::Error> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal(core, context, n),
            _ => bail!("Mask: does not support clips greater than 8 bits"),
        })
    }
}
