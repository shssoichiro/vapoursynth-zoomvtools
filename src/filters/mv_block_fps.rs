#![allow(warnings, reason = "not yet implemented")]

#[cfg(test)]
mod tests;

use std::{
    mem::size_of,
    num::{NonZeroU8, NonZeroUsize},
};

use anyhow::{Result, anyhow, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    map::OwnedMap,
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::{Framerate, VideoInfo},
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    mv_gof::MVGroupOfFrames,
    mv_plane::MVPlane,
    overlaps::{OverlapWindows, OverlapsFn, ToPixelsFn, select_overlaps, select_to_pixels},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, MVPlaneSet, Subpel},
    resize::SimpleResize,
    util::{
        FrameWindow, PixelInt, blend_plane, check_and_pad_mask_small, frame_window, get_dbg,
        get_dbg_mut, make_sad_mask_time, make_vector_occlusion_mask_time, median,
        output_num_frames, plane_with_padding, plane_with_padding_mut, reduce_fraction,
        resolve_target_fps,
    },
};

struct BlockFPSFunctions {
    overlaps: [OverlapsFn; 3],
    to_pixels: ToPixelsFn,
}

pub struct BlockFPS<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    source_num_frames: usize,
    super_clip: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    mode: u8,
    ml: f64,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: Subpel,
    super_mode_yuv: MVPlaneSet,
    super_levels: usize,
    blk_x_padded: NonZeroUsize,
    blk_y_padded: NonZeroUsize,
    width_padded: NonZeroUsize,
    height_padded: NonZeroUsize,
    width_padded_uv: NonZeroUsize,
    height_padded_uv: NonZeroUsize,
    width_uv: NonZeroUsize,
    height_uv: NonZeroUsize,
    v_pitch_y: NonZeroUsize,
    v_pitch_uv: NonZeroUsize,
    upsizer: SimpleResize,
    upsizer_uv: Option<SimpleResize>,
    over_wins: Option<OverlapWindows>,
    over_wins_uv: Option<OverlapWindows>,
    dst_temp_pitch_bytes: NonZeroUsize,
    dst_temp_pitch_bytes_uv: NonZeroUsize,
    blk_pitch_bytes: NonZeroUsize,
    fa: u64,
    fb: u64,
    functions: BlockFPSFunctions,
}

fn read_block_fps_super_props<'core>(
    super_clip: &Node<'core>,
) -> Result<(NonZeroUsize, usize, usize, Subpel, MVPlaneSet, usize)> {
    let evil = super_clip.get_frame(0).map_err(|err| {
        anyhow!("BlockFPS: failed to retrieve first frame from super clip. Error message: {err}")
    })?;

    let props = evil.props();
    let missing = "BlockFPS: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?";
    let invalid = "BlockFPS: parameters from super clip appear to be wrong.";

    let super_height = NonZeroUsize::new(
        usize::try_from(
            props
                .get_int("Super_height")
                .map_err(|_| anyhow!(missing))?,
        )
        .map_err(|_| anyhow!(invalid))?,
    )
    .ok_or_else(|| anyhow!(invalid))?;
    let super_hpad = usize::try_from(props.get_int("Super_hpad").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;
    let super_vpad = usize::try_from(props.get_int("Super_vpad").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;
    let super_pel = Subpel::try_from(props.get_int("Super_pel").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;
    let super_mode_yuv = MVPlaneSet::from_bits(
        u8::try_from(
            props
                .get_int("Super_modeyuv")
                .map_err(|_| anyhow!(missing))?,
        )
        .map_err(|_| anyhow!(invalid))?,
    )
    .ok_or_else(|| anyhow!(invalid))?;
    let super_levels = usize::try_from(
        props
            .get_int("Super_levels")
            .map_err(|_| anyhow!(missing))?,
    )
    .map_err(|_| anyhow!(invalid))?;

    Ok((
        super_height,
        super_hpad,
        super_vpad,
        super_pel,
        super_mode_yuv,
        super_levels,
    ))
}

fn select_functions(
    blk_size_x: NonZeroUsize,
    blk_size_y: NonZeroUsize,
    blk_size_uv_x: NonZeroUsize,
    blk_size_uv_y: NonZeroUsize,
    bits_per_sample: NonZeroU8,
) -> BlockFPSFunctions {
    if bits_per_sample.get() == 8 {
        BlockFPSFunctions {
            overlaps: [
                select_overlaps::<u8>(blk_size_x, blk_size_y),
                select_overlaps::<u8>(blk_size_uv_x, blk_size_uv_y),
                select_overlaps::<u8>(blk_size_uv_x, blk_size_uv_y),
            ],
            to_pixels: select_to_pixels::<u8>(),
        }
    } else {
        BlockFPSFunctions {
            overlaps: [
                select_overlaps::<u16>(blk_size_x, blk_size_y),
                select_overlaps::<u16>(blk_size_uv_x, blk_size_uv_y),
                select_overlaps::<u16>(blk_size_uv_x, blk_size_uv_y),
            ],
            to_pixels: select_to_pixels::<u16>(),
        }
    }
}

fn mult_masks(
    small_mask_f: &[u8],
    small_mask_b: &[u8],
    small_mask_o: &mut [u8],
    blk_x: usize,
    blk_y: usize,
) {
    for y in 0..blk_y {
        for x in 0..blk_x {
            let idx = y * blk_x + x;
            *get_dbg_mut(small_mask_o, idx) = ((*get_dbg(small_mask_f, idx) as u16
                * *get_dbg(small_mask_b, idx) as u16)
                / 255) as u8;
        }
    }
}

// TODO: C `MaskFun_AVX2.cpp` has AVX2 ResultBlock kernels.
#[expect(clippy::too_many_arguments, reason = "port C ResultBlock signature")]
fn result_block<T: PixelInt>(
    dst: &mut [T],
    dst_stride: usize,
    mcb: &[T],
    mcb_stride: usize,
    mcf: &[T],
    mcf_stride: usize,
    ref_plane: &[T],
    ref_stride: usize,
    src_plane: &[T],
    src_stride: usize,
    mask_b: &[u8],
    mask_stride: usize,
    mask_f: &[u8],
    mask_occ: &[u8],
    blk_size_x: usize,
    blk_size_y: usize,
    time256: i32,
    mode: u8,
    bits_per_sample: u8,
) {
    for y in 0..blk_size_y {
        for x in 0..blk_size_x {
            let dst_idx = y * dst_stride + x;
            let mcb_idx = y * mcb_stride + x;
            let mcf_idx = y * mcf_stride + x;
            let ref_idx = y * ref_stride + x;
            let src_idx = y * src_stride + x;
            let mask_idx = y * mask_stride + x;

            let mcb_val = <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(mcb, mcb_idx));
            let mcf_val = <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(mcf, mcf_idx));

            let value = match mode {
                0 => (mcb_val * time256 as u32 + mcf_val * (256 - time256) as u32) >> 8,
                1 => {
                    let mca = (mcb_val * time256 as u32 + mcf_val * (256 - time256) as u32) >> 8;
                    let ref_val =
                        <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(ref_plane, ref_idx));
                    let src_val =
                        <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(src_plane, src_idx));
                    median(ref_val, src_val, mca)
                }
                2 => {
                    let avg =
                        (<T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(ref_plane, ref_idx))
                            * time256 as u32
                            + <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(
                                src_plane, src_idx,
                            )) * (256 - time256) as u32)
                            >> 8;
                    median(avg, mcb_val, mcf_val)
                }
                3 | 6 => {
                    let mb = *get_dbg(mask_b, mask_idx) as u32;
                    let mf = *get_dbg(mask_f, mask_idx) as u32;
                    ((((mb * mcf_val + (255 - mb) * mcb_val + 255) >> 8) * time256 as u32)
                        + (((mf * mcb_val + (255 - mf) * mcf_val + 255) >> 8)
                            * (256 - time256) as u32))
                        >> 8
                }
                4 | 7 => {
                    let mb = *get_dbg(mask_b, mask_idx) as u32;
                    let mf = *get_dbg(mask_f, mask_idx) as u32;
                    let occ = *get_dbg(mask_occ, mask_idx) as u32;
                    let f = (mf * mcb_val + (255 - mf) * mcf_val + 255) >> 8;
                    let b = (mb * mcf_val + (255 - mb) * mcb_val + 255) >> 8;
                    let avg =
                        (<T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(ref_plane, ref_idx))
                            * time256 as u32
                            + <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(
                                src_plane, src_idx,
                            )) * (256 - time256) as u32
                            + 255)
                            >> 8;
                    let m = (b * time256 as u32 + f * (256 - time256) as u32) >> 8;
                    (avg * occ + m * (255 - occ) + 255) >> 8
                }
                5 | 8 => (*get_dbg(mask_occ, mask_idx) as u32) << (bits_per_sample - 8),
                _ => unreachable!("mode validated in constructor"),
            };

            *get_dbg_mut(dst, dst_idx) = T::from_u32_or_max_value(value);
        }
    }
}

impl<'core> BlockFPS<'core> {
    pub fn new(
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mode: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let mode = mode.unwrap_or(3);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0..=8).contains(&mode),
            "BlockFPS: mode must be between 0 and 8 (inclusive)."
        );

        let (super_height, super_hpad, super_vpad, super_pel, super_mode_yuv, super_levels) =
            read_block_fps_super_props(&super_clip)?;
        let mvbw_data = MVAnalysisData::from_vector_clip(&mvbw, "BlockFPS", "mvbw")?;
        let mvfw_data = MVAnalysisData::from_vector_clip(&mvfw, "BlockFPS", "mvfw")?;

        mvbw_data.scale_thscd(&mut thscd1, &mut thscd2, "BlockFPS")?;
        mvbw_data.check_similarity(&mvfw_data, "BlockFPS", "mvbw", "mvfw")?;

        ensure!(
            mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
            "BlockFPS: cannot use motion vectors with absolute frame references."
        );
        ensure!(
            mvbw_data.delta_frame == mvfw_data.delta_frame,
            "BlockFPS: mvbw and mvfw must be generated with the same delta."
        );
        ensure!(
            mvbw_data.is_backward,
            "BlockFPS: mvbw must be generated with isb=True."
        );
        ensure!(
            !mvfw_data.is_backward,
            "BlockFPS: mvfw must be generated with isb=False."
        );

        let mut info = clip.info();
        let source_num_frames = info.num_frames;
        let format = info.format;
        let resolution = match info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!(
                "BlockFPS: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            ),
        };

        if format.bits_per_sample() > 16
            || format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!(
                "BlockFPS: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            );
        }

        let source_fps = match info.framerate {
            Property::Constant(framerate)
                if framerate.numerator > 0 && framerate.denominator > 0 =>
            {
                framerate
            }
            _ => {
                bail!(
                    "BlockFPS: The input clip must have a frame rate. Invoke AssumeFPS if necessary."
                )
            }
        };

        let (target_num, target_den) =
            resolve_target_fps(source_fps, num.unwrap_or(25), den.unwrap_or(1))?;
        let fa = target_den
            .checked_mul(source_fps.numerator)
            .ok_or_else(|| anyhow!("BlockFPS: fps ratio overflow."))?;
        let fb = target_num
            .checked_mul(source_fps.denominator)
            .ok_or_else(|| anyhow!("BlockFPS: fps ratio overflow."))?;
        let (fa, fb) = reduce_fraction(fa, fb);

        info.framerate = Property::Constant(Framerate {
            numerator: target_num,
            denominator: target_den,
        });
        info.num_frames = output_num_frames(source_num_frames, fa, fb);

        ensure!(
            mvbw_data.width.get() == resolution.width
                && mvbw_data.height.get() == resolution.height,
            "BlockFPS: wrong source or super clip frame size."
        );

        let super_resolution = match super_clip.info().resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("super clip from mv.Super must be constant"),
        };
        let vectors_super_width = super_hpad
            .checked_mul(2)
            .and_then(|padding| super_resolution.width.checked_sub(padding))
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;

        ensure!(
            mvbw_data.height == super_height
                && mvbw_data.width.get() == vectors_super_width
                && mvbw_data.pel == super_pel,
            "BlockFPS: wrong source or super clip frame size."
        );

        let mut blk_x_padded = mvbw_data.blk_x.get();
        while blk_x_padded * (mvbw_data.blk_size_x.get() - mvbw_data.overlap_x)
            + mvbw_data.overlap_x
            < mvbw_data.width.get()
        {
            blk_x_padded += 1;
        }
        let mut blk_y_padded = mvbw_data.blk_y.get();
        while blk_y_padded * (mvbw_data.blk_size_y.get() - mvbw_data.overlap_y)
            + mvbw_data.overlap_y
            < mvbw_data.height.get()
        {
            blk_y_padded += 1;
        }

        let blk_x_padded = NonZeroUsize::new(blk_x_padded)
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let blk_y_padded = NonZeroUsize::new(blk_y_padded)
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let width_padded = NonZeroUsize::new(
            blk_x_padded.get() * (mvbw_data.blk_size_x.get() - mvbw_data.overlap_x)
                + mvbw_data.overlap_x,
        )
        .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let height_padded = NonZeroUsize::new(
            blk_y_padded.get() * (mvbw_data.blk_size_y.get() - mvbw_data.overlap_y)
                + mvbw_data.overlap_y,
        )
        .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;

        let x_ratio_uv = NonZeroUsize::from(mvbw_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(mvbw_data.y_ratio_uv);
        let width_padded_uv = NonZeroUsize::new(width_padded.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let height_padded_uv = NonZeroUsize::new(height_padded.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let width_uv = NonZeroUsize::new(mvbw_data.width.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let height_uv = NonZeroUsize::new(mvbw_data.height.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let v_pitch_y = NonZeroUsize::new((width_padded.get() + 15) & !15)
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let v_pitch_uv = NonZeroUsize::new((width_padded_uv.get() + 15) & !15)
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;

        let upsizer = SimpleResize::new(
            width_padded,
            height_padded,
            blk_x_padded,
            blk_y_padded,
            mvbw_data.width,
            mvbw_data.height,
            mvbw_data.pel,
        );
        let upsizer_uv = super_mode_yuv.contains(MVPlaneSet::UVPLANES).then(|| {
            SimpleResize::new(
                width_padded_uv,
                height_padded_uv,
                blk_x_padded,
                blk_y_padded,
                width_uv,
                height_uv,
                mvbw_data.pel,
            )
        });

        let blk_size_uv_x = NonZeroUsize::new(mvbw_data.blk_size_x.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let blk_size_uv_y = NonZeroUsize::new(mvbw_data.blk_size_y.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let (over_wins, over_wins_uv) = if mvbw_data.overlap_x > 0 || mvbw_data.overlap_y > 0 {
            let over_wins = Some(OverlapWindows::new(
                mvbw_data.blk_size_x,
                mvbw_data.blk_size_y,
                mvbw_data.overlap_x,
                mvbw_data.overlap_y,
            ));
            let over_wins_uv = super_mode_yuv.contains(MVPlaneSet::UVPLANES).then(|| {
                OverlapWindows::new(
                    blk_size_uv_x,
                    blk_size_uv_y,
                    mvbw_data.overlap_x / x_ratio_uv.get(),
                    mvbw_data.overlap_y / y_ratio_uv.get(),
                )
            });
            (over_wins, over_wins_uv)
        } else {
            (None, None)
        };

        let bytes_per_sample = format.bytes_per_sample() as usize;
        let dst_temp_pitch_bytes =
            NonZeroUsize::new(((mvbw_data.width.get() + 15) / 16) * 16 * bytes_per_sample * 2)
                .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let dst_temp_pitch_bytes_uv = NonZeroUsize::new(
            (((mvbw_data.width.get() / x_ratio_uv.get()) + 15) / 16) * 16 * bytes_per_sample * 2,
        )
        .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let blk_pitch_bytes =
            NonZeroUsize::new(((mvbw_data.blk_size_x.get() + 15) & !15) * bytes_per_sample)
                .ok_or_else(|| anyhow!("BlockFPS: wrong source or super clip frame size."))?;
        let functions = select_functions(
            mvbw_data.blk_size_x,
            mvbw_data.blk_size_y,
            blk_size_uv_x,
            blk_size_uv_y,
            mvbw_data.bits_per_sample,
        );

        Ok(Self {
            node: clip,
            info,
            source_num_frames,
            super_clip,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            mode: u8::try_from(mode).expect("mode range already validated"),
            ml,
            blend,
            thscd1,
            thscd2,
            super_hpad,
            super_vpad,
            super_pel,
            super_mode_yuv,
            super_levels,
            blk_x_padded,
            blk_y_padded,
            width_padded,
            height_padded,
            width_padded_uv,
            height_padded_uv,
            width_uv,
            height_uv,
            v_pitch_y,
            v_pitch_uv,
            upsizer,
            upsizer_uv,
            over_wins,
            over_wins_uv,
            dst_temp_pitch_bytes,
            dst_temp_pitch_bytes_uv,
            blk_pitch_bytes,
            fa,
            fb,
            functions,
        })
    }

    fn output_duration(&self) -> Result<(i64, i64)> {
        let framerate = match self.info.framerate {
            Property::Constant(framerate) => framerate,
            Property::Variable => bail!("BlockFPS: output framerate must be constant"),
        };
        let duration_num = i64::try_from(framerate.denominator)
            .map_err(|_| anyhow!("BlockFPS: output duration numerator overflow."))?;
        let duration_den = i64::try_from(framerate.numerator)
            .map_err(|_| anyhow!("BlockFPS: output duration denominator overflow."))?;
        Ok((duration_num, duration_den))
    }

    fn set_duration_props(&self, frame: &mut FrameRefMut<'core>) -> Result<()> {
        let (duration_num, duration_den) = self.output_duration()?;
        let mut props = frame.props_mut();
        props.set_int("_DurationNum", duration_num)?;
        props.set_int("_DurationDen", duration_den)?;
        Ok(())
    }

    fn copy_with_duration_props(
        &self,
        core: CoreRef<'core>,
        src: &FrameRef<'core>,
    ) -> Result<FrameRef<'core>> {
        let mut frame = FrameRefMut::copy_of(core, src);
        self.set_duration_props(&mut frame)?;
        Ok(frame.into())
    }

    fn blended_fallback<T: PixelInt>(
        &self,
        core: CoreRef<'core>,
        src: &FrameRef<'core>,
        reference: &FrameRef<'core>,
        time256: i32,
    ) -> Result<FrameRef<'core>> {
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("BlockFPS: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(src), self.info.format, resolution)
        };

        for plane in 0..self.info.format.plane_count() {
            let width = dst.width(plane);
            let height = dst.height(plane);
            let dst_stride = dst.stride(plane) / size_of::<T>();
            let src_stride = src.stride(plane) / size_of::<T>();
            let ref_stride = reference.stride(plane) / size_of::<T>();
            let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
            let src_plane = plane_with_padding::<T>(src, plane)?;
            let ref_plane = plane_with_padding::<T>(reference, plane)?;

            blend_plane(
                dst_plane, src_plane, ref_plane, dst_stride, src_stride, ref_stride, width, height,
                time256,
            );
        }

        self.set_duration_props(&mut dst)?;
        Ok(dst.into())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "block loop needs all data slices"
    )]
    fn plane_loop_no_overlap<T: PixelInt, const PLANE: usize>(
        &self,
        dst_plane: &mut [T],
        dst_stride: usize,
        src_plane_data: &[T],
        src_origin: usize,
        src_pitch: usize,
        src_mv_plane: &MVPlane,
        ref_plane_data: &[T],
        ref_origin: usize,
        ref_pitch: usize,
        ref_mv_plane: &MVPlane,
        mask_b: &[u8],
        mask_f: &[u8],
        mask_occ: &[u8],
        time256: i32,
        fgop_b: &FakeGroupOfPlanes,
        fgop_f: &FakeGroupOfPlanes,
    ) {
        let x_ratio = if PLANE == 0 {
            1
        } else {
            self.mvbw_data.x_ratio_uv.get() as i32
        };
        let y_ratio = if PLANE == 0 {
            1
        } else {
            self.mvbw_data.y_ratio_uv.get() as i32
        };
        let width = if PLANE == 0 {
            self.mvbw_data.width.get()
        } else {
            self.width_uv.get()
        };
        let height = if PLANE == 0 {
            self.mvbw_data.height.get()
        } else {
            self.height_uv.get()
        };
        let blk_size_x = if PLANE == 0 {
            self.mvbw_data.blk_size_x.get()
        } else {
            self.mvbw_data.blk_size_x.get() / self.mvbw_data.x_ratio_uv.get() as usize
        };
        let blk_size_y = if PLANE == 0 {
            self.mvbw_data.blk_size_y.get()
        } else {
            self.mvbw_data.blk_size_y.get() / self.mvbw_data.y_ratio_uv.get() as usize
        };
        let mask_pitch = if PLANE == 0 {
            self.v_pitch_y.get()
        } else {
            self.v_pitch_uv.get()
        };

        let blocks = self.mvbw_data.blk_x.get() * self.mvbw_data.blk_y.get();
        let mut dst_offset = 0;
        let mut src_offset = src_origin;
        let mut ref_offset = ref_origin;
        let mut mask_offset = 0;

        for i in 0..blocks {
            let block_b = fgop_b.get_block(0, i);
            let block_f = fgop_f.get_block(0, i);

            let mcb_offset = ref_mv_plane.get_pix_offset(
                (block_b.x * self.super_pel as i32 + ((block_b.vector.x * (256 - time256)) >> 8))
                    / x_ratio,
                (block_b.y * self.super_pel as i32 + ((block_b.vector.y * (256 - time256)) >> 8))
                    / y_ratio,
            );
            let mcf_offset = src_mv_plane.get_pix_offset(
                (block_f.x * self.super_pel as i32 + ((block_f.vector.x * time256) >> 8)) / x_ratio,
                (block_f.y * self.super_pel as i32 + ((block_f.vector.y * time256) >> 8)) / y_ratio,
            );

            result_block(
                get_dbg_mut(dst_plane, dst_offset..),
                dst_stride,
                get_dbg(ref_plane_data, mcb_offset..),
                ref_pitch,
                get_dbg(src_plane_data, mcf_offset..),
                src_pitch,
                get_dbg(ref_plane_data, ref_offset..),
                ref_pitch,
                get_dbg(src_plane_data, src_offset..),
                src_pitch,
                get_dbg(mask_b, mask_offset..),
                mask_pitch,
                get_dbg(mask_f, mask_offset..),
                get_dbg(mask_occ, mask_offset..),
                blk_size_x,
                blk_size_y,
                time256,
                self.mode,
                self.mvbw_data.bits_per_sample.get(),
            );

            dst_offset += blk_size_x;
            ref_offset += blk_size_x;
            src_offset += blk_size_x;
            mask_offset += blk_size_x;

            if (i + 1) % self.mvbw_data.blk_x.get() == 0 {
                blend_plane(
                    get_dbg_mut(dst_plane, dst_offset..),
                    get_dbg(src_plane_data, src_offset..),
                    get_dbg(ref_plane_data, ref_offset..),
                    dst_stride,
                    src_pitch,
                    ref_pitch,
                    width - blk_size_x * self.mvbw_data.blk_x.get(),
                    blk_size_y,
                    time256,
                );

                dst_offset += blk_size_y * dst_stride - blk_size_x * self.mvbw_data.blk_x.get();
                ref_offset += blk_size_y * ref_pitch - blk_size_x * self.mvbw_data.blk_x.get();
                src_offset += blk_size_y * src_pitch - blk_size_x * self.mvbw_data.blk_x.get();
                mask_offset += blk_size_y * mask_pitch - blk_size_x * self.mvbw_data.blk_x.get();
            }
        }

        blend_plane(
            get_dbg_mut(dst_plane, dst_offset..),
            get_dbg(src_plane_data, src_offset..),
            get_dbg(ref_plane_data, ref_offset..),
            dst_stride,
            src_pitch,
            ref_pitch,
            width,
            height - blk_size_y * self.mvbw_data.blk_y.get(),
            time256,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "overlap path needs full C parity state"
    )]
    fn plane_loop_overlap<T: PixelInt, const PLANE: usize>(
        &self,
        dst_plane: &mut [T],
        dst_stride_bytes: NonZeroUsize,
        src_plane_data: &[T],
        src_origin: usize,
        src_mv_plane: &MVPlane,
        ref_plane_data: &[T],
        ref_origin: usize,
        ref_mv_plane: &MVPlane,
        mask_b: &[u8],
        mask_f: &[u8],
        mask_occ: &[u8],
        time256: i32,
        fgop_b: &FakeGroupOfPlanes,
        fgop_f: &FakeGroupOfPlanes,
        width_b: NonZeroUsize,
        height_b: NonZeroUsize,
    ) {
        let x_ratio = if PLANE == 0 {
            1
        } else {
            self.mvbw_data.x_ratio_uv.get() as i32
        };
        let y_ratio = if PLANE == 0 {
            1
        } else {
            self.mvbw_data.y_ratio_uv.get() as i32
        };
        let overlap_x = if PLANE == 0 {
            self.mvbw_data.overlap_x
        } else {
            self.mvbw_data.overlap_x / self.mvbw_data.x_ratio_uv.get() as usize
        };
        let overlap_y = if PLANE == 0 {
            self.mvbw_data.overlap_y
        } else {
            self.mvbw_data.overlap_y / self.mvbw_data.y_ratio_uv.get() as usize
        };
        let blk_size_x = if PLANE == 0 {
            self.mvbw_data.blk_size_x.get()
        } else {
            self.mvbw_data.blk_size_x.get() / self.mvbw_data.x_ratio_uv.get() as usize
        };
        let blk_size_y = if PLANE == 0 {
            self.mvbw_data.blk_size_y.get()
        } else {
            self.mvbw_data.blk_size_y.get() / self.mvbw_data.y_ratio_uv.get() as usize
        };
        let src_pitch = src_mv_plane.stride.get();
        let ref_pitch = ref_mv_plane.stride.get();
        let mask_pitch = if PLANE == 0 {
            self.v_pitch_y.get()
        } else {
            self.v_pitch_uv.get()
        };
        let dst_temp_stride_bytes = if PLANE == 0 {
            self.dst_temp_pitch_bytes
        } else {
            self.dst_temp_pitch_bytes_uv
        };

        let mut dst_temp = vec![0u8; height_b.get() * dst_temp_stride_bytes.get()];
        let mut tmp_block =
            vec![T::default(); self.blk_pitch_bytes.get() / size_of::<T>() * blk_size_y];

        let over_wins = if PLANE == 0 {
            self.over_wins.as_ref()
        } else {
            self.over_wins_uv.as_ref()
        }
        .expect("overlap windows available when overlap path active");

        let mut dst_temp_offset_bytes = 0;
        let mut src_offset = src_origin;
        let mut ref_offset = ref_origin;
        let mut mask_offset = 0;
        for by in 0..self.mvbw_data.blk_y.get() {
            let wby =
                ((by + self.mvbw_data.blk_y.get() - 3) / (self.mvbw_data.blk_y.get() - 2)) * 3;
            let mut wbx = 0;
            let mut xx = 0;

            for bx in 0..self.mvbw_data.blk_x.get() {
                wbx = if bx == self.mvbw_data.blk_x.get() - 1 {
                    2
                } else {
                    wbx
                };
                let win_over = over_wins.get_window(wby + wbx);
                let i = by * self.mvbw_data.blk_x.get() + bx;
                let block_b = fgop_b.get_block(0, i);
                let block_f = fgop_f.get_block(0, i);

                let mcb_offset = ref_mv_plane.get_pix_offset(
                    (block_b.x * self.super_pel as i32
                        + ((block_b.vector.x * (256 - time256)) >> 8))
                        / x_ratio,
                    (block_b.y * self.super_pel as i32
                        + ((block_b.vector.y * (256 - time256)) >> 8))
                        / y_ratio,
                );
                let mcf_offset = src_mv_plane.get_pix_offset(
                    (block_f.x * self.super_pel as i32 + ((block_f.vector.x * time256) >> 8))
                        / x_ratio,
                    (block_f.y * self.super_pel as i32 + ((block_f.vector.y * time256) >> 8))
                        / y_ratio,
                );

                result_block(
                    &mut tmp_block,
                    self.blk_pitch_bytes.get() / size_of::<T>(),
                    get_dbg(ref_plane_data, mcb_offset..),
                    ref_pitch,
                    get_dbg(src_plane_data, mcf_offset..),
                    src_pitch,
                    get_dbg(ref_plane_data, ref_offset + xx..),
                    ref_pitch,
                    get_dbg(src_plane_data, src_offset + xx..),
                    src_pitch,
                    get_dbg(mask_b, mask_offset + xx..),
                    mask_pitch,
                    get_dbg(mask_f, mask_offset + xx..),
                    get_dbg(mask_occ, mask_offset + xx..),
                    blk_size_x,
                    blk_size_y,
                    time256,
                    self.mode,
                    self.mvbw_data.bits_per_sample.get(),
                );

                // TODO: C uses AVX2 overlap kernels in hot path
                unsafe {
                    (self.functions.overlaps[PLANE])(
                        get_dbg_mut(
                            &mut dst_temp,
                            (dst_temp_offset_bytes + xx * size_of::<T>() * 2)..,
                        )
                        .as_mut_ptr(),
                        dst_temp_stride_bytes,
                        tmp_block.as_ptr().cast(),
                        self.blk_pitch_bytes,
                        win_over.as_ptr(),
                        NonZeroUsize::new(blk_size_x).expect("non-zero block width"),
                    );
                }

                xx += blk_size_x - overlap_x;
                wbx = 1;
            }

            dst_temp_offset_bytes += dst_temp_stride_bytes.get() * (blk_size_y - overlap_y);
            src_offset += src_pitch * (blk_size_y - overlap_y);
            ref_offset += ref_pitch * (blk_size_y - overlap_y);
            mask_offset += mask_pitch * (blk_size_y - overlap_y);
        }

        // TODO: C uses AVX2 ToPixels kernels in hot path
        unsafe {
            (self.functions.to_pixels)(
                dst_plane.as_mut_ptr().cast(),
                dst_stride_bytes,
                dst_temp.as_ptr(),
                dst_temp_stride_bytes,
                width_b,
                height_b,
                self.mvbw_data.bits_per_sample,
            );
        }
    }

    fn get_frame_internal<T: PixelInt>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let off = usize::try_from(self.mvbw_data.delta_frame)
            .expect("delta_frame validated to be positive in constructor");
        let window = frame_window(n, self.fa, self.fb, off);
        let last_source = self.source_num_frames.saturating_sub(1);
        let left_clamped = window.nleft.min(last_source);
        let right_clamped = window.nright.min(last_source);

        if window.time256 == 0 {
            let src = self
                .node
                .get_frame_filter(context, left_clamped)
                .expect("frame is present");
            return self.copy_with_duration_props(core, &src);
        }

        if window.time256 == 256 {
            let src = self
                .node
                .get_frame_filter(context, right_clamped)
                .expect("frame is present");
            return self.copy_with_duration_props(core, &src);
        }

        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);
        let in_range =
            window.nleft < self.source_num_frames && window.nright < self.source_num_frames;

        let (is_usable_f, is_usable_b) = if in_range {
            let mvf = self
                .mvfw
                .get_frame_filter(context, window.nright)
                .expect("frame is present");
            fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
            let usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
            drop(mvf);

            let mvb = self
                .mvbw
                .get_frame_filter(context, window.nleft)
                .expect("frame is present");
            fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
            let usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
            drop(mvb);

            (usable_f, usable_b)
        } else {
            (false, false)
        };

        if !(is_usable_f && is_usable_b) {
            let src = self
                .node
                .get_frame_filter(context, left_clamped)
                .expect("frame is present");
            if !self.blend {
                return self.copy_with_duration_props(core, &src);
            }
            let reference = self
                .node
                .get_frame_filter(context, right_clamped)
                .expect("frame is present");
            return self.blended_fallback::<T>(core, &src, &reference, window.time256);
        }

        let src = self
            .super_clip
            .get_frame_filter(context, window.nleft)
            .expect("frame is present");
        let reference = self
            .super_clip
            .get_frame_filter(context, window.nright)
            .expect("frame is present");
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("BlockFPS: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        // SAFETY: byte strides are non-zero and divisible by pixel size.
        let src_strides_pixels = unsafe {
            (
                NonZeroUsize::new_unchecked(src.stride(0) / size_of::<T>()),
                (self.info.format.plane_count() > 1)
                    .then(|| NonZeroUsize::new_unchecked(src.stride(1) / size_of::<T>())),
                (self.info.format.plane_count() > 2)
                    .then(|| NonZeroUsize::new_unchecked(src.stride(2) / size_of::<T>())),
            )
        };
        // SAFETY: byte strides are non-zero and divisible by pixel size.
        let ref_strides_pixels = unsafe {
            (
                NonZeroUsize::new_unchecked(reference.stride(0) / size_of::<T>()),
                (self.info.format.plane_count() > 1)
                    .then(|| NonZeroUsize::new_unchecked(reference.stride(1) / size_of::<T>())),
                (self.info.format.plane_count() > 2)
                    .then(|| NonZeroUsize::new_unchecked(reference.stride(2) / size_of::<T>())),
            )
        };

        let mut src_gof = MVGroupOfFrames::new(
            self.super_levels,
            self.mvbw_data.width,
            self.mvbw_data.height,
            self.super_pel,
            self.super_hpad,
            self.super_vpad,
            self.super_mode_yuv,
            self.mvbw_data.x_ratio_uv,
            self.mvbw_data.y_ratio_uv,
            self.mvbw_data.bits_per_sample,
            src_strides_pixels,
            self.super_clip.info().format,
        )?;
        let mut ref_gof = MVGroupOfFrames::new(
            self.super_levels,
            self.mvbw_data.width,
            self.mvbw_data.height,
            self.super_pel,
            self.super_hpad,
            self.super_vpad,
            self.super_mode_yuv,
            self.mvbw_data.x_ratio_uv,
            self.mvbw_data.y_ratio_uv,
            self.mvbw_data.bits_per_sample,
            ref_strides_pixels,
            self.super_clip.info().format,
        )?;
        src_gof.update(src_strides_pixels);
        ref_gof.update(ref_strides_pixels);

        let src_planes = &get_dbg(&src_gof.frames, 0).planes;
        let ref_planes = &get_dbg(&ref_gof.frames, 0).planes;

        let mut mask_full_y_b = vec![0u8; self.height_padded.get() * self.v_pitch_y.get()];
        let mut mask_full_y_f = vec![0u8; self.height_padded.get() * self.v_pitch_y.get()];
        let mut mask_occ_y = vec![0u8; self.height_padded.get() * self.v_pitch_y.get()];
        let mut mask_full_uv_b = self
            .super_mode_yuv
            .contains(MVPlaneSet::UVPLANES)
            .then(|| vec![0u8; self.height_padded_uv.get() * self.v_pitch_uv.get()]);
        let mut mask_full_uv_f = self
            .super_mode_yuv
            .contains(MVPlaneSet::UVPLANES)
            .then(|| vec![0u8; self.height_padded_uv.get() * self.v_pitch_uv.get()]);
        let mut mask_occ_uv = self
            .super_mode_yuv
            .contains(MVPlaneSet::UVPLANES)
            .then(|| vec![0u8; self.height_padded_uv.get() * self.v_pitch_uv.get()]);

        if (3..=8).contains(&self.mode) {
            let sad_norm = 4.0
                / (self.ml
                    * self.mvbw_data.blk_size_x.get() as f64
                    * self.mvbw_data.blk_size_y.get() as f64);

            let mut back = if self.mode <= 5 {
                make_vector_occlusion_mask_time(
                    &fgop_b,
                    true,
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                    self.ml,
                    1.0,
                    self.mvbw_data.pel,
                    self.blk_x_padded.get(),
                    256 - window.time256,
                    self.mvbw_data.blk_size_x.get() - self.mvbw_data.overlap_x,
                    self.mvbw_data.blk_size_y.get() - self.mvbw_data.overlap_y,
                )
            } else {
                make_sad_mask_time(
                    &fgop_b,
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                    sad_norm,
                    1.0,
                    self.mvbw_data.pel,
                    self.blk_x_padded.get(),
                    256 - window.time256,
                    self.mvbw_data.blk_size_x.get() - self.mvbw_data.overlap_x,
                    self.mvbw_data.blk_size_y.get() - self.mvbw_data.overlap_y,
                    self.mvbw_data.bits_per_sample.get(),
                )
            };

            let mut forward = if self.mode <= 5 {
                make_vector_occlusion_mask_time(
                    &fgop_f,
                    false,
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                    self.ml,
                    1.0,
                    self.mvfw_data.pel,
                    self.blk_x_padded.get(),
                    window.time256,
                    self.mvfw_data.blk_size_x.get() - self.mvfw_data.overlap_x,
                    self.mvfw_data.blk_size_y.get() - self.mvfw_data.overlap_y,
                )
            } else {
                make_sad_mask_time(
                    &fgop_f,
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                    sad_norm,
                    1.0,
                    self.mvfw_data.pel,
                    self.blk_x_padded.get(),
                    window.time256,
                    self.mvfw_data.blk_size_x.get() - self.mvfw_data.overlap_x,
                    self.mvfw_data.blk_size_y.get() - self.mvfw_data.overlap_y,
                    self.mvfw_data.bits_per_sample.get(),
                )
            };

            check_and_pad_mask_small(
                &mut back,
                self.blk_x_padded.get(),
                self.blk_y_padded.get(),
                self.mvbw_data.blk_x.get(),
                self.mvbw_data.blk_y.get(),
            );
            check_and_pad_mask_small(
                &mut forward,
                self.blk_x_padded.get(),
                self.blk_y_padded.get(),
                self.mvfw_data.blk_x.get(),
                self.mvfw_data.blk_y.get(),
            );

            self.upsizer.resize_u8(
                &mut mask_full_y_b,
                self.v_pitch_y,
                &back,
                self.blk_x_padded,
                false,
            );
            self.upsizer.resize_u8(
                &mut mask_full_y_f,
                self.v_pitch_y,
                &forward,
                self.blk_x_padded,
                false,
            );

            if let (Some(mask_uv_b), Some(mask_uv_f), Some(upsizer_uv)) = (
                mask_full_uv_b.as_mut(),
                mask_full_uv_f.as_mut(),
                self.upsizer_uv.as_ref(),
            ) {
                upsizer_uv.resize_u8(mask_uv_b, self.v_pitch_uv, &back, self.blk_x_padded, false);
                upsizer_uv.resize_u8(
                    mask_uv_f,
                    self.v_pitch_uv,
                    &forward,
                    self.blk_x_padded,
                    false,
                );
            }

            if matches!(self.mode, 4 | 5 | 7 | 8) {
                let mut occ = vec![0u8; self.blk_x_padded.get() * self.blk_y_padded.get()];
                mult_masks(
                    &forward,
                    &back,
                    &mut occ,
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                );
                self.upsizer.resize_u8(
                    &mut mask_occ_y,
                    self.v_pitch_y,
                    &occ,
                    self.blk_x_padded,
                    false,
                );
                if let (Some(mask_uv), Some(upsizer_uv)) =
                    (mask_occ_uv.as_mut(), self.upsizer_uv.as_ref())
                {
                    upsizer_uv.resize_u8(mask_uv, self.v_pitch_uv, &occ, self.blk_x_padded, false);
                }
            }
        }

        let src_plane_y = plane_with_padding::<T>(&src, 0)?;
        let ref_plane_y = plane_with_padding::<T>(&reference, 0)?;
        let dst_stride_y_bytes = dst.stride(0);
        let dst_plane_y = plane_with_padding_mut::<T>(&mut dst, 0)?;
        let src_pitch_y = src.stride(0) / size_of::<T>();
        let ref_pitch_y = reference.stride(0) / size_of::<T>();
        let dst_pitch_y = dst_stride_y_bytes / size_of::<T>();
        let src_origin_y = self.super_hpad + self.super_vpad * src_pitch_y;
        let ref_origin_y = self.super_hpad + self.super_vpad * ref_pitch_y;

        let width_b = NonZeroUsize::new(
            self.mvbw_data.blk_x.get()
                * (self.mvbw_data.blk_size_x.get() - self.mvbw_data.overlap_x)
                + self.mvbw_data.overlap_x,
        )
        .expect("non-zero width_b");
        let height_b = NonZeroUsize::new(
            self.mvbw_data.blk_y.get()
                * (self.mvbw_data.blk_size_y.get() - self.mvbw_data.overlap_y)
                + self.mvbw_data.overlap_y,
        )
        .expect("non-zero height_b");

        if self.mvbw_data.overlap_x == 0 && self.mvbw_data.overlap_y == 0 {
            self.plane_loop_no_overlap::<T, 0>(
                dst_plane_y,
                dst_pitch_y,
                src_plane_y,
                src_origin_y,
                src_pitch_y,
                get_dbg(src_planes, 0),
                ref_plane_y,
                ref_origin_y,
                ref_pitch_y,
                get_dbg(ref_planes, 0),
                &mask_full_y_b,
                &mask_full_y_f,
                &mask_occ_y,
                window.time256,
                &fgop_b,
                &fgop_f,
            );
        } else {
            blend_plane(
                get_dbg_mut(dst_plane_y, width_b.get()..),
                get_dbg(src_plane_y, src_origin_y + width_b.get()..),
                get_dbg(ref_plane_y, ref_origin_y + width_b.get()..),
                dst_pitch_y,
                src_pitch_y,
                ref_pitch_y,
                self.mvbw_data.width.get() - width_b.get(),
                height_b.get(),
                window.time256,
            );
            blend_plane(
                get_dbg_mut(dst_plane_y, height_b.get() * dst_pitch_y..),
                get_dbg(src_plane_y, src_origin_y + height_b.get() * src_pitch_y..),
                get_dbg(ref_plane_y, ref_origin_y + height_b.get() * ref_pitch_y..),
                dst_pitch_y,
                src_pitch_y,
                ref_pitch_y,
                self.mvbw_data.width.get(),
                self.mvbw_data.height.get() - height_b.get(),
                window.time256,
            );

            self.plane_loop_overlap::<T, 0>(
                dst_plane_y,
                NonZeroUsize::new(dst_stride_y_bytes).expect("non-zero stride"),
                src_plane_y,
                src_origin_y,
                get_dbg(src_planes, 0),
                ref_plane_y,
                ref_origin_y,
                get_dbg(ref_planes, 0),
                &mask_full_y_b,
                &mask_full_y_f,
                &mask_occ_y,
                window.time256,
                &fgop_b,
                &fgop_f,
                width_b,
                height_b,
            );
        }

        if self.info.format.plane_count() > 1 {
            let width_b_uv =
                NonZeroUsize::new(width_b.get() / self.mvbw_data.x_ratio_uv.get() as usize)
                    .expect("non-zero uv width_b");
            let height_b_uv =
                NonZeroUsize::new(height_b.get() / self.mvbw_data.y_ratio_uv.get() as usize)
                    .expect("non-zero uv height_b");

            for plane in [1_usize, 2] {
                let src_plane_uv = plane_with_padding::<T>(&src, plane)?;
                let ref_plane_uv = plane_with_padding::<T>(&reference, plane)?;
                let dst_stride_uv_bytes = dst.stride(plane);
                let dst_plane_uv = plane_with_padding_mut::<T>(&mut dst, plane)?;
                let src_pitch_uv = src.stride(plane) / size_of::<T>();
                let ref_pitch_uv = reference.stride(plane) / size_of::<T>();
                let dst_pitch_uv = dst_stride_uv_bytes / size_of::<T>();
                let src_origin_uv = self.super_hpad / self.mvbw_data.x_ratio_uv.get() as usize
                    + (self.super_vpad / self.mvbw_data.y_ratio_uv.get() as usize) * src_pitch_uv;
                let ref_origin_uv = self.super_hpad / self.mvbw_data.x_ratio_uv.get() as usize
                    + (self.super_vpad / self.mvbw_data.y_ratio_uv.get() as usize) * ref_pitch_uv;

                let mask_b_uv = mask_full_uv_b
                    .as_deref()
                    .expect("uv mask exists when uv planes are present");
                let mask_f_uv = mask_full_uv_f
                    .as_deref()
                    .expect("uv mask exists when uv planes are present");
                let mask_o_uv = mask_occ_uv
                    .as_deref()
                    .expect("uv mask exists when uv planes are present");

                if self.mvbw_data.overlap_x == 0 && self.mvbw_data.overlap_y == 0 {
                    self.plane_loop_no_overlap::<T, 1>(
                        dst_plane_uv,
                        dst_pitch_uv,
                        src_plane_uv,
                        src_origin_uv,
                        src_pitch_uv,
                        get_dbg(src_planes, plane),
                        ref_plane_uv,
                        ref_origin_uv,
                        ref_pitch_uv,
                        get_dbg(ref_planes, plane),
                        mask_b_uv,
                        mask_f_uv,
                        mask_o_uv,
                        window.time256,
                        &fgop_b,
                        &fgop_f,
                    );
                } else {
                    blend_plane(
                        get_dbg_mut(dst_plane_uv, width_b_uv.get()..),
                        get_dbg(src_plane_uv, src_origin_uv + width_b_uv.get()..),
                        get_dbg(ref_plane_uv, ref_origin_uv + width_b_uv.get()..),
                        dst_pitch_uv,
                        src_pitch_uv,
                        ref_pitch_uv,
                        self.width_uv.get() - width_b_uv.get(),
                        height_b_uv.get(),
                        window.time256,
                    );
                    blend_plane(
                        get_dbg_mut(dst_plane_uv, height_b_uv.get() * dst_pitch_uv..),
                        get_dbg(
                            src_plane_uv,
                            src_origin_uv + height_b_uv.get() * src_pitch_uv..,
                        ),
                        get_dbg(
                            ref_plane_uv,
                            ref_origin_uv + height_b_uv.get() * ref_pitch_uv..,
                        ),
                        dst_pitch_uv,
                        src_pitch_uv,
                        ref_pitch_uv,
                        self.width_uv.get(),
                        self.height_uv.get() - height_b_uv.get(),
                        window.time256,
                    );

                    self.plane_loop_overlap::<T, 1>(
                        dst_plane_uv,
                        NonZeroUsize::new(dst_stride_uv_bytes).expect("non-zero stride"),
                        src_plane_uv,
                        src_origin_uv,
                        get_dbg(src_planes, plane),
                        ref_plane_uv,
                        ref_origin_uv,
                        get_dbg(ref_planes, plane),
                        mask_b_uv,
                        mask_f_uv,
                        mask_o_uv,
                        window.time256,
                        &fgop_b,
                        &fgop_f,
                        width_b_uv,
                        height_b_uv,
                    );
                }
            }
        }

        self.set_duration_props(&mut dst)?;
        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for BlockFPS<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        let info = self.info;
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        let off = usize::try_from(self.mvbw_data.delta_frame)
            .expect("delta_frame validated to be positive in constructor");
        let window = frame_window(n, self.fa, self.fb, off);
        let last_source = self.source_num_frames.saturating_sub(1);

        if window.time256 == 0 {
            self.node
                .request_frame_filter(context, window.nleft.min(last_source));
            return Ok(None);
        }

        if window.time256 == 256 {
            self.node
                .request_frame_filter(context, window.nright.min(last_source));
            return Ok(None);
        }

        if window.nleft < self.source_num_frames && window.nright < self.source_num_frames {
            self.mvfw.request_frame_filter(context, window.nright);
            self.mvbw.request_frame_filter(context, window.nleft);
            self.super_clip.request_frame_filter(context, window.nleft);
            self.super_clip.request_frame_filter(context, window.nright);
        }

        self.node
            .request_frame_filter(context, window.nleft.min(last_source));
        if self.blend {
            self.node
                .request_frame_filter(context, window.nright.min(last_source));
        }

        Ok(None)
    }

    fn get_frame(
        &self,
        _api: API,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        crate::trace_support::with_trace(|| match self.info.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("BlockFPS: does not support clips greater than 16 bits"),
        })
    }
}
