#[cfg(test)]
mod tests;

use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, anyhow, bail};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::Property,
    video_info::{Resolution, VideoInfo},
};

use crate::{
    mv_gof::MVGroupOfFrames,
    mv_plane::MVPlane,
    params::{MVPlaneSet, Subpel},
    util::{PixelInt, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut, vs_bitblt},
};

fn merge_planes_to_big<T: PixelInt, const PEL: usize>(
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
                    let src_offset = plane.get_absolute_pix_offset(
                        (x * PEL + sub_x) as i32,
                        (y * PEL + sub_y) as i32,
                    );
                    *get_dbg_mut(dst, dst_row + x * PEL + sub_x) = *get_dbg(src, src_offset);
                }
            }
        }
    }
}

fn merge_4_planes_to_big<T: PixelInt>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    merge_planes_to_big::<T, 2>(dst, dst_pitch, src, plane);
}

fn merge_16_planes_to_big<T: PixelInt>(
    dst: &mut [T],
    dst_pitch: NonZeroUsize,
    src: &[T],
    plane: &MVPlane,
) {
    merge_planes_to_big::<T, 4>(dst, dst_pitch, src, plane);
}

pub struct Finest<'core> {
    /// Input clip
    super_clip: Node<'core>,
    info: VideoInfo<'core>,
    width: NonZeroUsize,
    height: NonZeroUsize,
    super_hpad: usize,
    super_vpad: usize,
    super_pel: Subpel,
    super_mode_yuv: MVPlaneSet,
    super_levels: usize,
    x_ratio_uv: NonZeroU8,
    y_ratio_uv: NonZeroU8,
}

impl<'core> Finest<'core> {
    pub fn new(super_clip: Node<'core>) -> Result<Self> {
        let mut info = super_clip.info();
        let resolution = match info.resolution {
            Property::Variable => {
                bail!(
                    "Finest: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
                )
            }
            Property::Constant(resolution) => resolution,
        };

        let format = info.format;
        if format.bits_per_sample() > 16
            || format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!(
                "Finest: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
            );
        }

        let evil = match super_clip.get_frame(0) {
            Ok(frame) => frame,
            Err(e) => {
                bail!("Finest: failed to retrieve first frame from super clip. Error message: {e}")
            }
        };

        let super_props = evil.props();
        let super_props_err = "Finest: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?";
        let super_props_err2 = "Finest: parameters from super clip appear to be wrong.";

        let height = NonZeroUsize::new(
            usize::try_from(
                super_props
                    .get_int("Super_height")
                    .map_err(|_| anyhow!(super_props_err))?,
            )
            .map_err(|_| anyhow!(super_props_err2))?,
        )
        .ok_or_else(|| anyhow!(super_props_err2))?;
        let super_hpad = usize::try_from(
            super_props
                .get_int("Super_hpad")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_vpad = usize::try_from(
            super_props
                .get_int("Super_vpad")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_pel = Subpel::try_from(
            super_props
                .get_int("Super_pel")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;
        let super_mode_yuv = MVPlaneSet::from_bits(
            u8::try_from(
                super_props
                    .get_int("Super_modeyuv")
                    .map_err(|_| anyhow!(super_props_err))?,
            )
            .map_err(|_| anyhow!(super_props_err2))?,
        )
        .ok_or_else(|| anyhow!(super_props_err2))?;
        let super_levels = usize::try_from(
            super_props
                .get_int("Super_levels")
                .map_err(|_| anyhow!(super_props_err))?,
        )
        .map_err(|_| anyhow!(super_props_err2))?;

        let width = NonZeroUsize::new(
            resolution
                .width
                .checked_sub(super_hpad * 2)
                .ok_or_else(|| anyhow!(super_props_err2))?,
        )
        .ok_or_else(|| anyhow!(super_props_err2))?;

        let x_ratio_uv = NonZeroU8::new(1 << format.sub_sampling_w())
            .expect("subsampling ratio should never be zero");
        let y_ratio_uv = NonZeroU8::new(1 << format.sub_sampling_h())
            .expect("subsampling ratio should never be zero");
        let pel = usize::from(u8::from(super_pel));

        info.resolution = Property::Constant(Resolution {
            width: (width.get() + super_hpad * 2) * pel,
            height: (height.get() + super_vpad * 2) * pel,
        });

        Ok(Self {
            super_clip,
            info,
            width,
            height,
            super_hpad,
            super_vpad,
            super_pel,
            super_mode_yuv,
            super_levels,
            x_ratio_uv,
            y_ratio_uv,
        })
    }

    #[cfg_attr(feature = "tracing", tracing::instrument(skip_all))]
    fn get_frame_internal<T: PixelInt>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .super_clip
            .get_frame_filter(context, n)
            .expect("Finest: called get_frame_filter before request_frame_filter");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => unreachable!("Finest constructor rejects variable resolution"),
        };

        // SAFETY: output planes are fully initialized before returning.
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        for plane in 0..self.info.format.plane_count() {
            plane_with_padding_mut::<T>(&mut dest, plane)?.fill(T::default());
        }

        let src_strides_pixels = (
            NonZeroUsize::new(src.stride(0) / size_of::<T>())
                .expect("Finest: Y source stride must be non-zero"),
            (self.info.format.plane_count() > 1).then(|| {
                NonZeroUsize::new(src.stride(1) / size_of::<T>())
                    .expect("Finest: U source stride must be non-zero")
            }),
            (self.info.format.plane_count() > 2).then(|| {
                NonZeroUsize::new(src.stride(2) / size_of::<T>())
                    .expect("Finest: V source stride must be non-zero")
            }),
        );
        let dest_strides_pixels = (
            NonZeroUsize::new(dest.stride(0) / size_of::<T>())
                .expect("Finest: Y destination stride must be non-zero"),
            (self.info.format.plane_count() > 1).then(|| {
                NonZeroUsize::new(dest.stride(1) / size_of::<T>())
                    .expect("Finest: U destination stride must be non-zero")
            }),
            (self.info.format.plane_count() > 2).then(|| {
                NonZeroUsize::new(dest.stride(2) / size_of::<T>())
                    .expect("Finest: V destination stride must be non-zero")
            }),
        );

        if self.super_pel == Subpel::Full {
            for plane in 0..self.info.format.plane_count() {
                let src_plane = plane_with_padding::<T>(&src, plane)?;
                let width = NonZeroUsize::new(dest.width(plane))
                    .expect("Finest: destination width is zero");
                let height = NonZeroUsize::new(dest.height(plane))
                    .expect("Finest: destination height is zero");
                let dst_plane = plane_with_padding_mut::<T>(&mut dest, plane)?;
                let src_pitch = match plane {
                    0 => src_strides_pixels.0,
                    1 => src_strides_pixels
                        .1
                        .expect("Finest: U source stride should exist"),
                    2 => src_strides_pixels
                        .2
                        .expect("Finest: V source stride should exist"),
                    _ => unreachable!(),
                };
                let dst_pitch = match plane {
                    0 => dest_strides_pixels.0,
                    1 => dest_strides_pixels
                        .1
                        .expect("Finest: U destination stride should exist"),
                    2 => dest_strides_pixels
                        .2
                        .expect("Finest: V destination stride should exist"),
                    _ => unreachable!(),
                };
                vs_bitblt(dst_plane, dst_pitch, src_plane, src_pitch, width, height);
            }

            return Ok(dest.into());
        }

        let gof = MVGroupOfFrames::new(
            self.super_levels,
            self.width,
            self.height,
            self.super_pel,
            self.super_hpad,
            self.super_vpad,
            self.super_mode_yuv,
            self.x_ratio_uv,
            self.y_ratio_uv,
            NonZeroU8::new(self.info.format.bits_per_sample())
                .expect("Finest: bits per sample should be non-zero"),
            src_strides_pixels,
            self.info.format,
        )?;
        let finest_planes = &get_dbg(&gof.frames, 0).planes;

        for plane in 0..self.info.format.plane_count() {
            if (self.super_mode_yuv.bits() & (1 << plane)) == 0 {
                continue;
            }

            let mv_plane = get_dbg(finest_planes, plane);
            let src_plane = plane_with_padding::<T>(&src, plane)?;
            let dst_plane = plane_with_padding_mut::<T>(&mut dest, plane)?;
            let dst_pitch = match plane {
                0 => dest_strides_pixels.0,
                1 => dest_strides_pixels
                    .1
                    .expect("Finest: U destination stride should exist"),
                2 => dest_strides_pixels
                    .2
                    .expect("Finest: V destination stride should exist"),
                _ => unreachable!(),
            };

            match self.super_pel {
                Subpel::Half => {
                    merge_4_planes_to_big(dst_plane, dst_pitch, src_plane, mv_plane);
                }
                Subpel::Quarter => {
                    merge_16_planes_to_big(dst_plane, dst_pitch, src_plane, mv_plane);
                }
                Subpel::Full => unreachable!(),
            }
        }

        Ok(dest.into())
    }
}

impl<'core> Filter<'core> for Finest<'core> {
    fn video_info(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        let info = self.info;
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<Option<vapoursynth::prelude::FrameRef<'core>>, anyhow::Error> {
        self.super_clip.request_frame_filter(context, n);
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
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Finest: does not support clips greater than 16 bits"),
        })
    }
}
