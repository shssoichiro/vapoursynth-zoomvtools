#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Result, anyhow, bail, ensure};
use semisafe::result::unwrap as semisafe_res_unwrap;
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;

use crate::{
    analysis::MVAnalysisData,
    fake::group_of_planes::FakeGroupOfPlanes,
    frame::{FramePlanesMut, FrameView, PlaneSizeTuple},
    params::Subpel,
    resize::SimpleResize,
    util::Pixel,
    video::{ColorFamily, SampleType, VideoInfo},
};

/// Options used to construct [`FlowBlur`].
#[derive(Debug, Clone, Copy)]
pub struct FlowBlurOptions {
    /// Blur strength in the `0.0..=200.0` percent range.
    pub blur: f64,
    /// Number of temporal samples used during the blur.
    pub prec: i32,
}

/// Motion-compensated temporal blur filter.
pub struct FlowBlur {
    backward_data: MVAnalysisData,
    forward_data: MVAnalysisData,
    blur256: i32,
    prec: i32,
    width_uv: Option<NonZeroUsize>,
    height_uv: Option<NonZeroUsize>,
    h_padding_uv: usize,
    v_padding_uv: usize,
    vector_pitch_y: NonZeroUsize,
    vector_pitch_uv: Option<NonZeroUsize>,
    upsizer: VectorResize,
    upsizer_uv: Option<VectorResize>,
}

enum VectorResize {
    Legacy(SimpleResize),
    Padded(Q14Resize),
}

struct Q14Resize {
    bx: usize,
    by: usize,
    x: Vec<(usize, usize, i32)>,
    y: Vec<(usize, usize, i32)>,
    horizontal_first: bool,
    hpad: usize,
    vpad: usize,
    pel: usize,
}

#[derive(Debug)]
struct ResizedVectorPair {
    vx_full: Vec<i16>,
    vy_full: Vec<i16>,
}

impl FlowBlur {
    /// Builds a flow-blur filter from validated clip and vector metadata.
    ///
    /// # Errors
    /// Returns an error if the clip format, vector metadata, or options are invalid.
    #[inline]
    pub fn new(
        info: VideoInfo,
        backward_data: MVAnalysisData,
        forward_data: MVAnalysisData,
        options: FlowBlurOptions,
    ) -> Result<Self> {
        Self::build(info, backward_data, forward_data, options, false)
    }

    /// Builds a flow blur using Q14 vector expansion and padded-reference bounds.
    ///
    /// The reference must contain the full padded pel raster for each plane.
    ///
    /// # Errors
    /// Returns an error for incompatible metadata, invalid geometry or options.
    pub fn new_with_padded_vectors(
        info: VideoInfo,
        backward_data: MVAnalysisData,
        forward_data: MVAnalysisData,
        options: FlowBlurOptions,
    ) -> Result<Self> {
        Self::build(info, backward_data, forward_data, options, true)
    }

    fn build(
        info: VideoInfo,
        backward_data: MVAnalysisData,
        forward_data: MVAnalysisData,
        options: FlowBlurOptions,
        padded: bool,
    ) -> Result<Self> {
        ensure!(
            (0.0..=200.0).contains(&options.blur),
            "FlowBlur: blur must be between 0 and 200 % (inclusive)."
        );
        ensure!(options.prec >= 1, "FlowBlur: prec must be at least 1.");

        let format = info.format;
        if format.bits_per_sample.get() > 16 {
            bail!("FlowBlur: input clip must be 8-16 bits");
        }
        if format.sample_type != SampleType::Integer {
            bail!("FlowBlur: input clip must be integer super_format");
        }
        if ![ColorFamily::Yuv, ColorFamily::Gray].contains(&format.color_family)
            || format.sub_sampling_w > 1
            || format.sub_sampling_h > 1
        {
            bail!("FlowBlur: input clip must be GRAY, 420, 422, 440, or 444");
        }

        ensure!(
            backward_data.width == forward_data.width
                && backward_data.height == forward_data.height
                && backward_data.blk_x == forward_data.blk_x
                && backward_data.blk_y == forward_data.blk_y
                && backward_data.pel == forward_data.pel
                && backward_data.h_padding == forward_data.h_padding
                && backward_data.v_padding == forward_data.v_padding
                && backward_data.x_ratio_uv == forward_data.x_ratio_uv
                && backward_data.y_ratio_uv == forward_data.y_ratio_uv,
            "FlowBlur: mvbw and mvfw must use matching geometry."
        );
        ensure!(
            info.resolution.width == backward_data.width.get()
                && info.resolution.height == backward_data.height.get(),
            "FlowBlur: wrong source or super clip frame size."
        );
        let expected_x_ratio = 1usize << usize::from(format.sub_sampling_w);
        let expected_y_ratio = 1usize << usize::from(format.sub_sampling_h);
        ensure!(
            backward_data.x_ratio_uv.get() as usize == expected_x_ratio
                && backward_data.y_ratio_uv.get() as usize == expected_y_ratio,
            "FlowBlur: input clip subsampling does not match vector metadata."
        );

        if !padded {
            ensure!(
                backward_data.blk_x.get() > 1 && backward_data.blk_y.get() > 1,
                "FlowBlur: legacy resize requires at least two blocks per axis."
            );
        }
        let include_chroma = format.color_family == ColorFamily::Yuv;
        let x_ratio_uv = NonZeroUsize::from(backward_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(backward_data.y_ratio_uv);
        let extent = if padded {
            ensure!(
                backward_data.blk_size_x == forward_data.blk_size_x
                    && backward_data.blk_size_y == forward_data.blk_size_y
                    && backward_data.overlap_x == forward_data.overlap_x
                    && backward_data.overlap_y == forward_data.overlap_y,
                "FlowBlur: mvbw and mvfw must use matching block geometry."
            );
            let extent =
                |size: usize, overlap: usize, blocks: usize, visible: usize| -> Result<usize> {
                    let step = size
                        .checked_sub(overlap)
                        .filter(|&n| n > 0)
                        .ok_or_else(|| anyhow!("FlowBlur: invalid block overlap"))?;
                    let extent = blocks
                        .checked_mul(step)
                        .and_then(|n| n.checked_add(overlap))
                        .filter(|&n| i32::try_from(n).is_ok())
                        .ok_or_else(|| anyhow!("FlowBlur: block extent overflow"))?;
                    ensure!(
                        blocks <= visible
                            && visible.saturating_sub(extent) < step.saturating_add(size),
                        "FlowBlur: invalid block extent"
                    );
                    Ok(extent)
                };
            let ex = extent(
                backward_data.blk_size_x.get(),
                backward_data.overlap_x,
                backward_data.blk_x.get(),
                backward_data.width.get(),
            )?;
            let ey = extent(
                backward_data.blk_size_y.get(),
                backward_data.overlap_y,
                backward_data.blk_y.get(),
                backward_data.height.get(),
            )?;
            if include_chroma {
                ensure!(
                    [backward_data.width.get(), backward_data.h_padding, ex]
                        .iter()
                        .all(|n| n % x_ratio_uv.get() == 0)
                        && [backward_data.height.get(), backward_data.v_padding, ey]
                            .iter()
                            .all(|n| n % y_ratio_uv.get() == 0),
                    "FlowBlur: chroma geometry is not aligned."
                );
            }
            Some((ex, ey))
        } else {
            None
        };
        let make_resize = |width: NonZeroUsize,
                           height: NonZeroUsize,
                           xr: usize,
                           yr: usize|
         -> Result<VectorResize> {
            if let Some((ex, ey)) = extent {
                Ok(VectorResize::Padded(Q14Resize::new(
                    backward_data.blk_x.get(),
                    backward_data.blk_y.get(),
                    width.get(),
                    height.get(),
                    ex / xr,
                    ey / yr,
                    backward_data.h_padding / xr,
                    backward_data.v_padding / yr,
                    backward_data.pel as usize,
                )?))
            } else {
                Ok(VectorResize::Legacy(SimpleResize::new(
                    width,
                    height,
                    backward_data.blk_x,
                    backward_data.blk_y,
                    width,
                    height,
                    backward_data.pel,
                )))
            }
        };
        let (width_uv, height_uv, vector_pitch_uv, upsizer_uv) = if include_chroma {
            let width_uv = NonZeroUsize::new(backward_data.width.get() / x_ratio_uv.get())
                .ok_or_else(|| anyhow!("FlowBlur: wrong source or super clip frame size."))?;
            let height_uv = NonZeroUsize::new(backward_data.height.get() / y_ratio_uv.get())
                .ok_or_else(|| anyhow!("FlowBlur: wrong source or super clip frame size."))?;
            let upsizer_uv = make_resize(width_uv, height_uv, x_ratio_uv.get(), y_ratio_uv.get())?;
            (
                Some(width_uv),
                Some(height_uv),
                Some(width_uv),
                Some(upsizer_uv),
            )
        } else {
            (None, None, None, None)
        };

        let upsizer = make_resize(backward_data.width, backward_data.height, 1, 1)?;
        Ok(Self {
            backward_data,
            forward_data,
            blur256: (options.blur * 256.0 / 200.0) as i32,
            prec: options.prec,
            width_uv,
            height_uv,
            h_padding_uv: backward_data.h_padding / x_ratio_uv.get(),
            v_padding_uv: backward_data.v_padding / y_ratio_uv.get(),
            vector_pitch_y: backward_data.width,
            vector_pitch_uv,
            upsizer,
            upsizer_uv,
        })
    }

    /// Returns whether both vector fields pass the supplied scene-change thresholds.
    #[must_use]
    #[inline]
    pub fn vectors_are_usable(
        &self,
        backward: &FakeGroupOfPlanes,
        forward: &FakeGroupOfPlanes,
        thscd1: u64,
        thscd2: u64,
    ) -> bool {
        backward.is_usable(thscd1, thscd2) && forward.is_usable(thscd1, thscd2)
    }

    /// Renders one blurred frame into `output`.
    ///
    /// # Errors
    /// Returns an error if the frame, vectors, or output buffers do not match the filter
    /// configuration.
    #[inline]
    pub fn render_frame<T: Pixel>(
        &self,
        reference: &FrameView<'_, T>,
        output: &mut FramePlanesMut<'_, T>,
        output_pitch: PlaneSizeTuple,
        backward: &FakeGroupOfPlanes,
        forward: &FakeGroupOfPlanes,
    ) -> Result<()> {
        let padded = matches!(self.upsizer, VectorResize::Padded(_));
        if padded {
            for fake in [backward, forward] {
                let plane = fake.plane(0);
                ensure!(
                    plane.blk_x == self.backward_data.blk_x
                        && plane.blk_y == self.backward_data.blk_y
                        && plane.blk_size_x == self.backward_data.blk_size_x
                        && plane.blk_size_y == self.backward_data.blk_size_y
                        && plane.overlap_x == self.backward_data.overlap_x
                        && plane.overlap_y == self.backward_data.overlap_y
                        && plane.pel == self.backward_data.pel
                        && plane.blocks.len()
                            >= self.backward_data.blk_x.get() * self.backward_data.blk_y.get(),
                    "FlowBlur: vector grid does not match configuration"
                );
            }
            for plane in 0..if self.width_uv.is_some() { 3 } else { 1 } {
                let (width, height, hpad, vpad) = if plane == 0 {
                    (
                        self.backward_data.width.get(),
                        self.backward_data.height.get(),
                        self.backward_data.h_padding,
                        self.backward_data.v_padding,
                    )
                } else {
                    (
                        self.width_uv.expect("chroma width").get(),
                        self.height_uv.expect("chroma height").get(),
                        self.h_padding_uv,
                        self.v_padding_uv,
                    )
                };
                let pel = self.backward_data.pel as usize;
                let row = (width + 2 * hpad) * pel;
                let rows = (height + 2 * vpad) * pel;
                let ref_stride = reference.pitch_for_plane(plane)?.get();
                let dst_stride = pitch_for_plane(output_pitch, plane)?.get();
                let span = |stride: usize, height: usize, width: usize| {
                    stride
                        .checked_mul(height - 1)
                        .and_then(|n| n.checked_add(width))
                        .filter(|&n| isize::try_from(n).is_ok())
                };
                ensure!(
                    ref_stride >= row
                        && span(ref_stride, rows, row)
                            .is_some_and(|n| n <= reference.plane(plane).map_or(0, |p| p.len())),
                    "FlowBlur: invalid padded reference span"
                );
                ensure!(
                    dst_stride >= width
                        && span(dst_stride, height, width)
                            .is_some_and(|n| n <= output.plane(plane).map_or(0, |p| p.len())),
                    "FlowBlur: invalid output span"
                );
            }
        }
        let (vx_small_y_b, vy_small_y_b) = make_vector_small_masks(
            backward,
            self.backward_data.blk_x.get(),
            self.backward_data.blk_y.get(),
            padded,
        );
        let (vx_small_y_f, vy_small_y_f) = make_vector_small_masks(
            forward,
            self.forward_data.blk_x.get(),
            self.forward_data.blk_y.get(),
            padded,
        );
        let vectors_y_b = resize_vector_pair(
            &self.upsizer,
            self.backward_data.blk_x,
            self.vector_pitch_y,
            &vx_small_y_b,
            &vy_small_y_b,
        );
        let vectors_y_f = resize_vector_pair(
            &self.upsizer,
            self.forward_data.blk_x,
            self.vector_pitch_y,
            &vx_small_y_f,
            &vy_small_y_f,
        );

        {
            let ref_stride = reference.pitch_for_plane(0)?;
            let dst_stride = pitch_for_plane(output_pitch, 0)?;
            let ref_origin_offset = reference_origin_offset(
                ref_stride,
                self.backward_data.h_padding,
                self.backward_data.v_padding,
                self.backward_data.pel,
            );
            let ref_plane = reference.plane(0)?;
            let dst_plane = output.plane_mut(0)?;

            flow_blur_plane(
                dst_plane,
                dst_stride.get(),
                ref_plane,
                ref_stride.get(),
                ref_origin_offset,
                &vectors_y_b.vx_full,
                &vectors_y_f.vx_full,
                &vectors_y_b.vy_full,
                &vectors_y_f.vy_full,
                self.vector_pitch_y.get(),
                self.backward_data.width.get(),
                self.backward_data.height.get(),
                self.blur256,
                self.prec,
                self.backward_data.pel,
            );
        }

        if let Some(upsizer_uv) = &self.upsizer_uv {
            let vx_small_uv_b = vector_small_mask_y_to_uv(
                &vx_small_y_b,
                self.backward_data.x_ratio_uv.get() as usize,
            );
            let vy_small_uv_b = vector_small_mask_y_to_uv(
                &vy_small_y_b,
                self.backward_data.y_ratio_uv.get() as usize,
            );
            let vx_small_uv_f = vector_small_mask_y_to_uv(
                &vx_small_y_f,
                self.forward_data.x_ratio_uv.get() as usize,
            );
            let vy_small_uv_f = vector_small_mask_y_to_uv(
                &vy_small_y_f,
                self.forward_data.y_ratio_uv.get() as usize,
            );

            let vectors_uv_b = resize_vector_pair(
                upsizer_uv,
                self.backward_data.blk_x,
                self.vector_pitch_uv.expect("chroma pitch must exist"),
                &vx_small_uv_b,
                &vy_small_uv_b,
            );
            let vectors_uv_f = resize_vector_pair(
                upsizer_uv,
                self.forward_data.blk_x,
                self.vector_pitch_uv.expect("chroma pitch must exist"),
                &vx_small_uv_f,
                &vy_small_uv_f,
            );

            for plane in [1_usize, 2] {
                let ref_stride = reference.pitch_for_plane(plane)?;
                let dst_stride = pitch_for_plane(output_pitch, plane)?;
                let ref_origin_offset = reference_origin_offset(
                    ref_stride,
                    self.h_padding_uv,
                    self.v_padding_uv,
                    self.backward_data.pel,
                );
                let ref_plane = reference.plane(plane)?;
                let dst_plane = output.plane_mut(plane)?;

                flow_blur_plane(
                    dst_plane,
                    dst_stride.get(),
                    ref_plane,
                    ref_stride.get(),
                    ref_origin_offset,
                    &vectors_uv_b.vx_full,
                    &vectors_uv_f.vx_full,
                    &vectors_uv_b.vy_full,
                    &vectors_uv_f.vy_full,
                    self.vector_pitch_uv.expect("chroma pitch must exist").get(),
                    self.width_uv.expect("chroma width must exist").get(),
                    self.height_uv.expect("chroma height must exist").get(),
                    self.blur256,
                    self.prec,
                    self.backward_data.pel,
                );
            }
        }

        Ok(())
    }
}

fn flow_blur_plane<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    reference: &[T],
    ref_stride: usize,
    ref_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    vector_pitch: usize,
    width: usize,
    height: usize,
    blur256: i32,
    prec: i32,
    pel: Subpel,
) {
    let pel_log = pel.log();

    for y in 0..height {
        for x in 0..width {
            let ref_index = ref_origin_offset
                + ((y * ref_stride) << pel_log) as isize
                + (x << pel_log) as isize;
            let center_index = semisafe_res_unwrap(usize::try_from(ref_index));
            let mut blurred_sum: u64 =
                <T as num_traits::AsPrimitive<u64>>::as_(*semisafe_get(reference, center_index));

            let vx_f0 = *semisafe_get(vx_full_f, y * vector_pitch + x) as i32 * blur256;
            let vy_f0 = *semisafe_get(vy_full_f, y * vector_pitch + x) as i32 * blur256;
            let m_f = (vx_f0.abs().max(vy_f0.abs()) / prec) >> 8;
            if m_f > 0 {
                let step_x = vx_f0 / m_f;
                let step_y = vy_f0 / m_f;
                let mut vx = step_x;
                let mut vy = step_y;
                for _ in 0..m_f {
                    let sample_index =
                        ref_index + (vy >> 8) as isize * ref_stride as isize + (vx >> 8) as isize;
                    let sample_index = semisafe_res_unwrap(usize::try_from(sample_index));
                    blurred_sum += <T as num_traits::AsPrimitive<u64>>::as_(*semisafe_get(
                        reference,
                        sample_index,
                    ));
                    vx += step_x;
                    vy += step_y;
                }
            }

            let vx_b0 = *semisafe_get(vx_full_b, y * vector_pitch + x) as i32 * blur256;
            let vy_b0 = *semisafe_get(vy_full_b, y * vector_pitch + x) as i32 * blur256;
            let m_b = (vx_b0.abs().max(vy_b0.abs()) / prec) >> 8;
            if m_b > 0 {
                let step_x = vx_b0 / m_b;
                let step_y = vy_b0 / m_b;
                let mut vx = step_x;
                let mut vy = step_y;
                for _ in 0..m_b {
                    let sample_index =
                        ref_index + (vy >> 8) as isize * ref_stride as isize + (vx >> 8) as isize;
                    let sample_index = semisafe_res_unwrap(usize::try_from(sample_index));
                    blurred_sum += <T as num_traits::AsPrimitive<u64>>::as_(*semisafe_get(
                        reference,
                        sample_index,
                    ));
                    vx += step_x;
                    vy += step_y;
                }
            }

            let denominator = (m_f + m_b + 1) as u64;
            *semisafe_get_mut(dst, y * dst_stride + x) =
                T::from_u32_or_max_value((blurred_sum / denominator) as u32);
        }
    }
}

fn make_vector_small_masks(
    fake_gop: &FakeGroupOfPlanes,
    blk_x: usize,
    blk_y: usize,
    padded: bool,
) -> (Vec<i16>, Vec<i16>) {
    let mut vx = vec![0; blk_x * blk_y];
    let mut vy = vec![0; blk_x * blk_y];

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            let convert = |v: i32| {
                if padded {
                    v.clamp(i16::MIN as i32, i16::MAX as i32) as i16
                } else {
                    v as i16
                }
            };
            *semisafe_get_mut(&mut vx, bx + by * blk_x) = convert(block.vector.x);
            *semisafe_get_mut(&mut vy, bx + by * blk_x) = convert(block.vector.y);
        }
    }

    (vx, vy)
}

fn vector_small_mask_y_to_uv(v_small_y: &[i16], ratio_uv: usize) -> Vec<i16> {
    v_small_y
        .iter()
        .map(|value| if ratio_uv == 2 { *value >> 1 } else { *value })
        .collect()
}

fn resize_vector_pair(
    upsizer: &VectorResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
) -> ResizedVectorPair {
    let (vx_full, vy_full) = match upsizer {
        VectorResize::Legacy(resize) => (
            resize.resize_i16_to_vec(vec_pitch, vx_small, blk_stride, true),
            resize.resize_i16_to_vec(vec_pitch, vy_small, blk_stride, false),
        ),
        VectorResize::Padded(resize) => {
            let mut vx = resize.resize(vx_small);
            let mut vy = resize.resize(vy_small);
            let width = resize.x.len();
            let height = resize.y.len();
            for y in 0..height {
                for x in 0..width {
                    let idx = y * width + x;
                    let min_x = -(((x + resize.hpad) * resize.pel) as i32);
                    let max_x = ((width + resize.hpad - x) * resize.pel - 1) as i32;
                    let min_y = -(((y + resize.vpad) * resize.pel) as i32);
                    let max_y = ((height + resize.vpad - y) * resize.pel - 1) as i32;
                    let a = semisafe_get_mut(&mut vx, idx);
                    *a = i32::from(*a).clamp(min_x, max_x) as i16;
                    let b = semisafe_get_mut(&mut vy, idx);
                    *b = i32::from(*b).clamp(min_y, max_y) as i16;
                }
            }
            (vx, vy)
        }
    };
    ResizedVectorPair { vx_full, vy_full }
}

impl Q14Resize {
    fn new(
        bx: usize,
        by: usize,
        width: usize,
        height: usize,
        extent_x: usize,
        extent_y: usize,
        hpad: usize,
        vpad: usize,
        pel: usize,
    ) -> Result<Self> {
        ensure!(
            extent_x > 0
                && extent_y > 0
                && width
                    .checked_mul(height)
                    .is_some_and(|n| n <= isize::MAX as usize / 8)
                && width.checked_mul(by).is_some()
                && bx.checked_mul(height).is_some()
                && bx.checked_mul(by).is_some()
                && width
                    .checked_add(hpad)
                    .and_then(|n| n.checked_add(hpad))
                    .and_then(|n| n.checked_mul(pel))
                    .is_some_and(|n| i32::try_from(n).is_ok())
                && height
                    .checked_add(vpad)
                    .and_then(|n| n.checked_add(vpad))
                    .and_then(|n| n.checked_mul(pel))
                    .is_some_and(|n| i32::try_from(n).is_ok()),
            "FlowBlur: invalid padded geometry"
        );
        let xs = extent_x as f64 / bx as f64;
        let ys = extent_y as f64 / by as f64;
        // COMPAT: Keep resize2's cost expression unfused for pass-order decisions.
        #[allow(clippy::suboptimal_flops)]
        let horizontal_first =
            2.0 * xs.max(1.0) + xs * ys.max(1.0) < ys.max(1.0) + 2.0 * ys * xs.max(1.0);
        Ok(Self {
            bx,
            by,
            x: Self::axis(width, extent_x, bx),
            y: Self::axis(height, extent_y, by),
            horizontal_first,
            hpad,
            vpad,
            pel,
        })
    }

    fn axis(size: usize, extent: usize, blocks: usize) -> Vec<(usize, usize, i32)> {
        (0..size)
            .map(|p| {
                let pos = ((p.min(extent - 1) as f64 + 0.5) * blocks as f64 / extent as f64 - 0.5)
                    .clamp(0.0, (blocks - 1) as f64);
                let lo = pos.floor() as usize;
                (
                    lo,
                    (lo + 1).min(blocks - 1),
                    ((pos - lo as f64) * 16384.0).round_ties_even() as i32,
                )
            })
            .collect()
    }
    const fn blend(a: i32, b: i32, weight: i32) -> i32 {
        (a * (16384 - weight) + b * weight + 8192) >> 14
    }
    fn resize(&self, src: &[i16]) -> Vec<i16> {
        let (bx, by) = (self.bx, self.by);
        let (x, y) = (&self.x, &self.y);
        let (width, height) = (x.len(), y.len());
        let blend = Self::blend;
        let mut out = vec![0; width * height];
        if self.horizontal_first {
            let mut tmp = vec![0; width * by];
            for row in 0..by {
                for (col, &(lo, hi, weight)) in x.iter().enumerate() {
                    *semisafe_get_mut(&mut tmp, row * width + col) = blend(
                        i32::from(*semisafe_get(src, row * bx + lo)),
                        i32::from(*semisafe_get(src, row * bx + hi)),
                        weight,
                    );
                }
            }
            for (row, &(lo, hi, weight)) in y.iter().enumerate() {
                for col in 0..width {
                    *semisafe_get_mut(&mut out, row * width + col) = blend(
                        *semisafe_get(&tmp, lo * width + col),
                        *semisafe_get(&tmp, hi * width + col),
                        weight,
                    ) as i16;
                }
            }
        } else {
            let mut tmp = vec![0; bx * height];
            for (row, &(lo, hi, weight)) in y.iter().enumerate() {
                for col in 0..bx {
                    *semisafe_get_mut(&mut tmp, row * bx + col) = blend(
                        i32::from(*semisafe_get(src, lo * bx + col)),
                        i32::from(*semisafe_get(src, hi * bx + col)),
                        weight,
                    );
                }
            }
            for row in 0..height {
                for (col, &(lo, hi, weight)) in x.iter().enumerate() {
                    *semisafe_get_mut(&mut out, row * width + col) = blend(
                        *semisafe_get(&tmp, row * bx + lo),
                        *semisafe_get(&tmp, row * bx + hi),
                        weight,
                    ) as i16;
                }
            }
        }
        out
    }
}

fn pitch_for_plane(pitch: PlaneSizeTuple, plane: usize) -> Result<NonZeroUsize> {
    match plane {
        0 => Ok(pitch.0),
        1 => pitch
            .1
            .ok_or_else(|| anyhow!("requested plane 1 is not available")),
        2 => pitch
            .2
            .ok_or_else(|| anyhow!("requested plane 2 is not available")),
        _ => bail!("requested plane {plane} is not available"),
    }
}

#[inline]
const fn reference_origin_offset(
    stride: NonZeroUsize,
    h_padding: usize,
    v_padding: usize,
    pel: Subpel,
) -> isize {
    (stride.get() * v_padding * pel as usize + h_padding * pel as usize) as isize
}
