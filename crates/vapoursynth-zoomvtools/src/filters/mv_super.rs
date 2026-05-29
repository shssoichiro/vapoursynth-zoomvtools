#[cfg(test)]
mod tests;

use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::{Result, bail};
use vapoursynth::{
    format::{ColorFamily, Format, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::Filter,
    prelude::Property,
    video_info::Resolution,
};
use zoomvtools::{
    filters::super_filter::{Super as CoreSuper, SuperOptions as CoreSuperOptions, SuperPelClip},
    video::{
        ColorFamily as CoreColorFamily, Resolution as CoreResolution, SampleType as CoreSampleType,
    },
};

use crate::{
    mv_plane::{plane_height_luma, plane_width_luma},
    params::{ReduceFilter, Subpel, SubpelMethod},
    util::{Pixel, frame_planes_mut, frame_view_from_vs},
};

/// Get source clip and prepare special "super" clip with multilevel
/// (hierarchical scaled) frames data. The super clip is used by both `MAnalyse`
/// and motion compensation (client) functions.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "cached constructor metadata remains available for wrapper-local tests"
    )
)]
pub struct Super<'core> {
    /// Input clip
    clip: Node<'core>,
    /// Horizontal padding added to source frame (both left and right).
    /// Small padding is added for more correct motion estimation near frame
    /// borders.
    hpad: usize,
    /// Vertical padding added to source frame (both top and bottom).
    vpad: usize,
    /// Accuracy of the motion estimation. Value can only be 1, 2 or 4.
    ///
    /// - 1 means a precision to the pixel
    /// - 2 means a precision to half a pixel,
    /// - 4 means a precision to quarter a pixel, produced by spatial
    ///   interpolation (more accurate but slower and not always better due to
    ///   big level scale step).
    pel: Subpel,
    /// Number of hierarchical levels in super clip frames. `Analyse` is needed
    /// in all levels, but for other client functions single finest level is
    /// enough (coarser levels are not used).
    ///
    /// Default `0` = auto, all levels are produced
    levels: usize,
    /// If set to true, it allows to also prepare chroma planes in super clip.
    chroma: bool,
    /// subpixel interpolation method for pel=2,4.
    ///
    /// - 0 for soft interpolation (bilinear)
    /// - 1 for bicubic interpolation (4-tap Catmull-Rom)
    /// - 2 for sharper Wiener interpolation (6-tap, similar o Lanczos).
    sharp: SubpelMethod,
    /// Hierarchical levels smoothing and reducing (halving) filter.
    ///
    /// - 0 is simple 4 pixels averaging like unfiltered `SimpleResize`
    /// - 1 is triangle (shifted) filter like `ReduceBy2` for more smoothing
    ///   (decrease aliasing)
    /// - 2 is triangle filter like `BilinearResize` for even more smoothing
    /// - 3 is quadratic filter for even more smoothing
    /// - 4 is cubic filter like `BicubicResize(b=1, c=0)` for even more
    ///   smoothing
    rfilter: ReduceFilter,
    /// Optional upsampled source clip instead of using internal subpixel
    /// interpolation (for `pel>1`). Pixels at rows and columns positions
    /// multiple to `pel` (0,2,4,... for `pel=2`) (without padding) must be
    /// original source pixels, other pixels must be interpolated.
    ///
    /// Example for `pel=2`:
    /// `LanczosResize(width*2,height*2,src_left=0.25,src_top=0.25)`
    ///
    /// Another useful example is EEDI2 edge-directed resampling.
    pelclip: Option<Node<'core>>,

    // Internal fields
    width: NonZeroUsize,
    height: NonZeroUsize,
    format: Format<'core>,
    super_width: NonZeroUsize,
    super_height: NonZeroUsize,
    x_ratio_uv: NonZeroU8,
    y_ratio_uv: NonZeroU8,
    is_pelclip_padded: bool,
    core: CoreSuper,
}

impl<'core> Super<'core> {
    pub fn new(
        clip: Node<'core>,
        hpad: Option<i64>,
        vpad: Option<i64>,
        pel: Option<i64>,
        levels: Option<i64>,
        chroma: Option<i64>,
        sharp: Option<i64>,
        rfilter: Option<i64>,
        pelclip: Option<Node<'core>>,
    ) -> Result<Self> {
        // Parse arguments
        let hpad = hpad.map_or(Ok(16), usize::try_from)?;
        let vpad = vpad.map_or(Ok(16), usize::try_from)?;
        let pel = pel.map_or(Ok(Subpel::Half), Subpel::try_from)?;
        let mut levels = levels.map_or(Ok(0), usize::try_from)?;
        let mut chroma = chroma.is_none_or(|chroma| chroma > 0);
        let sharp = sharp.map_or(Ok(SubpelMethod::Wiener), SubpelMethod::try_from)?;
        let rfilter = rfilter.map_or(Ok(ReduceFilter::Bilinear), ReduceFilter::try_from)?;

        // Validate video info
        let video_info = clip.info();
        let (width, height) = match video_info.resolution {
            vapoursynth::prelude::Property::Variable => {
                bail!("Super: variable resolution input clips are not supported")
            }
            // SAFETY: width and height must be positive
            vapoursynth::prelude::Property::Constant(resolution) => unsafe {
                (
                    NonZeroUsize::new_unchecked(resolution.width),
                    NonZeroUsize::new_unchecked(resolution.height),
                )
            },
        };
        let format = video_info.format;
        if format.bits_per_sample() > 16 {
            bail!("Super: input clip must be 8-16 bits");
        }
        if format.sample_type() != SampleType::Integer {
            bail!("Super: input clip must be integer format");
        }
        if ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!("Super: input clip must be GRAY, 420, 422, 440, or 444");
        }

        // Compute internal parameters
        if format.color_family() == ColorFamily::Gray {
            chroma = false;
        }

        // SAFETY: operation cannot result in zero
        let (x_ratio_uv, y_ratio_uv) = unsafe {
            (
                NonZeroU8::new_unchecked(1 << format.sub_sampling_w()),
                NonZeroU8::new_unchecked(1 << format.sub_sampling_h()),
            )
        };

        let mut levels_max = 0;
        while plane_height_luma(height, levels_max, y_ratio_uv, vpad).get()
            >= y_ratio_uv.get() as usize * 2
            && plane_width_luma(width, levels_max, x_ratio_uv, hpad).get()
                >= x_ratio_uv.get() as usize * 2
        {
            levels_max += 1;
        }
        if levels == 0 || levels > levels_max {
            levels = levels_max;
        }
        debug_assert!(levels > 0);

        // Validate `pelclip` video info
        let (use_pelclip, is_pelclip_padded) = if let Some(ref pelclip) = pelclip {
            let pelclip_info = pelclip.info();
            let (pelclip_w, pelclip_h) = match pelclip_info.resolution {
                vapoursynth::prelude::Property::Variable => {
                    bail!("Super: 'pelclip' must be constant resolution")
                }
                // SAFETY: width and height must be positive
                vapoursynth::prelude::Property::Constant(resolution) => unsafe {
                    (
                        NonZeroUsize::new_unchecked(resolution.width),
                        NonZeroUsize::new_unchecked(resolution.height),
                    )
                },
            };
            if pelclip_info.format != format {
                bail!("Super: 'pelclip' must have same format as input clip");
            }

            if pel >= Subpel::Half {
                let pel = NonZeroU8::from(pel).into();
                if pelclip_w == width.saturating_mul(pel) && pelclip_h == height.saturating_mul(pel)
                {
                    (true, false)
                } else if pelclip_w == width.saturating_add(hpad * 2).saturating_mul(pel)
                    && pelclip_h == height.saturating_add(vpad * 2).saturating_mul(pel)
                {
                    (true, true)
                } else {
                    bail!(
                        "Super: 'pelclip' dimensions must be multiples of the input clip's \
                         dimensions"
                    );
                }
            } else {
                (false, false)
            }
        } else {
            (false, false)
        };

        let core = CoreSuper::new(
            core_video_info(video_info)?,
            CoreSuperOptions {
                hpad,
                vpad,
                pel,
                levels,
                chroma,
                sharp,
                rfilter,
            },
        )?;
        let super_info = core.super_info();
        levels = super_info.levels;
        let mut super_width = NonZeroUsize::new(core.output_resolution().width)
            .expect("core super width should be non-zero");
        let mut super_height = NonZeroUsize::new(core.output_resolution().height)
            .expect("core super height should be non-zero");
        if y_ratio_uv.get() == 2 && super_height.get() & 1 > 0 {
            super_height = super_height.saturating_add(1);
        }
        if x_ratio_uv.get() == 2 && super_width.get() & 1 > 0 {
            super_width = super_width.saturating_add(1);
        }

        Ok(Self {
            clip,
            hpad,
            vpad,
            pel,
            levels,
            chroma,
            sharp,
            rfilter,
            pelclip: if use_pelclip { pelclip } else { None },
            width,
            height,
            format,
            super_width,
            super_height,
            x_ratio_uv,
            y_ratio_uv,
            is_pelclip_padded,
            core,
        })
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "mv_super::get_frame_internal")
    )]
    fn get_frame_internal<T: Pixel>(
        &self,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let src = self
            .clip
            .get_frame_filter(context, n)
            .expect("Super: called get_frame_filter before request_frame_filter (clip)");

        let src_pel = self.pelclip.as_ref().map(|pelclip| {
            pelclip.get_frame_filter(context, n).expect(
                "Super: called get_frame_filter before request_frame_filter (pelclip), this \
                 should not happen!",
            )
        });

        // SAFETY: We write to the planes before returning
        let mut dest = unsafe {
            FrameRefMut::new_uninitialized(
                core,
                Some(&src),
                self.format,
                Resolution {
                    width: self.super_width.get(),
                    height: self.super_height.get(),
                },
            )
        };
        let plane_count = self.format.plane_count();
        let src_view = frame_view_from_vs::<T>(&src, plane_count)?;
        let output_pitch = (
            NonZeroUsize::new(dest.stride(0) / size_of::<T>())
                .expect("Super: Y destination stride must be non-zero"),
            (plane_count > 1).then(|| {
                NonZeroUsize::new(dest.stride(1) / size_of::<T>())
                    .expect("Super: U destination stride must be non-zero")
            }),
            (plane_count > 2).then(|| {
                NonZeroUsize::new(dest.stride(2) / size_of::<T>())
                    .expect("Super: V destination stride must be non-zero")
            }),
        );
        let pel_view = src_pel
            .as_ref()
            .map(|pel_clip| frame_view_from_vs::<T>(pel_clip, plane_count))
            .transpose()?;
        let pel_clip = pel_view.as_ref().map(|frame| SuperPelClip {
            frame,
            is_padded: self.is_pelclip_padded,
        });
        let mut output_planes = frame_planes_mut::<T>(&mut dest, plane_count)?;
        self.core
            .render_frame(&src_view, pel_clip, &mut output_planes, output_pitch)?;

        if n == 0 {
            // Set properties for the first frame
            let mut props = dest.props_mut();
            let super_info = self.core.super_info();
            props.set_int("Super_height", super_info.height.get() as i64)?;
            props.set_int("Super_hpad", super_info.hpad as i64)?;
            props.set_int("Super_vpad", super_info.vpad as i64)?;
            props.set_int("Super_pel", u8::from(super_info.pel) as i64)?;
            props.set_int("Super_modeyuv", super_info.mode_yuv.bits() as i64)?;
            props.set_int("Super_levels", super_info.levels as i64)?;
        }

        Ok(dest.into())
    }
}

fn core_video_info<'core>(
    info: vapoursynth::video_info::VideoInfo<'core>,
) -> Result<zoomvtools::video::VideoInfo> {
    let resolution = match info.resolution {
        Property::Variable => bail!("Super: variable resolution input clips are not supported"),
        Property::Constant(resolution) => resolution,
    };
    let format = info.format;

    Ok(zoomvtools::video::VideoInfo {
        format: zoomvtools::video::VideoFormat {
            color_family: match format.color_family() {
                ColorFamily::Gray => CoreColorFamily::Gray,
                ColorFamily::YUV => CoreColorFamily::Yuv,
                _ => bail!("Super: input clip must be GRAY, 420, 422, 440, or 444"),
            },
            sample_type: CoreSampleType::Integer,
            bits_per_sample: NonZeroU8::new(format.bits_per_sample())
                .expect("VapourSynth bit depth cannot be zero"),
            bytes_per_sample: NonZeroU8::new(format.bytes_per_sample())
                .expect("VapourSynth byte size cannot be zero"),
            sub_sampling_w: format.sub_sampling_w(),
            sub_sampling_h: format.sub_sampling_h(),
        },
        resolution: CoreResolution {
            width: resolution.width,
            height: resolution.height,
        },
        num_frames: info.num_frames,
    })
}

impl<'core> Filter<'core> for Super<'core> {
    fn video_info(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
    ) -> Vec<vapoursynth::video_info::VideoInfo<'core>> {
        let mut info = self.clip.info();
        info.resolution = Property::Constant(Resolution {
            width: self.super_width.get(),
            height: self.super_height.get(),
        });
        vec![info]
    }

    fn get_frame_initial(
        &self,
        _api: vapoursynth::prelude::API,
        _core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<Option<vapoursynth::prelude::FrameRef<'core>>, anyhow::Error> {
        self.clip.request_frame_filter(context, n);
        if let Some(ref pelclip) = self.pelclip {
            pelclip.request_frame_filter(context, n);
        }
        Ok(None)
    }

    fn get_frame(
        &self,
        _api: vapoursynth::prelude::API,
        core: vapoursynth::core::CoreRef<'core>,
        context: vapoursynth::plugins::FrameContext,
        n: usize,
    ) -> std::result::Result<vapoursynth::prelude::FrameRef<'core>, anyhow::Error> {
        crate::trace_support::with_trace(|| match self.format.bytes_per_sample() {
            1 => self.get_frame_internal::<u8>(core, context, n),
            2 => self.get_frame_internal::<u16>(core, context, n),
            _ => bail!("Super: does not support clips greater than 16 bits"),
        })
    }
}
