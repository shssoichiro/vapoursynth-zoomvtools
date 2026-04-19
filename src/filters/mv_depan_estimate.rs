mod fft;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::mem::size_of;
use std::num::NonZeroUsize;
use std::sync::Mutex;

use anyhow::{Result, bail, ensure};
use fftw::array::AlignedVec;
use fftw::{
    plan::{C2RPlan, C2RPlan32, R2CPlan, R2CPlan32},
    types::{Flag, c32},
};
use num_traits::{AsPrimitive, NumCast};
use vapoursynth::{
    core::CoreRef,
    format::{ColorFamily, SampleType},
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};

use self::fft::{
    MotionVectorResult, get_motion_vector, get_plane_fft, mult_conj_data2d, showcorrelation,
};
use crate::util::{
    PixelIntOrFloat, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut,
};

/// Stage 1-3 merged filter: estimates camera pan motion via cross-correlation
/// of frame-pair FFTs. One `DepanEstimate` replaces three C filter instances
/// (`Stage1`/`Stage2`/`Stage3` in `MVDepan.cpp`).
pub struct DepanEstimate<'core> {
    clip: Node<'core>,
    info: VideoInfo<'core>,

    // User params (mirror `DepanEstimateData` in MVDepan.cpp).
    trust_limit: f32,
    winx: NonZeroUsize,
    winy: NonZeroUsize,
    wleft: usize,
    wtop: usize,
    dxmax: usize,
    dymax: usize,
    zoommax: f32,
    stab: f32,
    pixaspect: f32,
    show_info: bool,
    show: bool,
    fields: bool,
    tff: Option<bool>,

    // Derived.
    pixel_max: u32,
    /// Complex-entry count for FFT output: `winy * (winx/2 + 1)`.
    fftsize: NonZeroUsize,

    // FFTW plans (R2C forward, C2R inverse).
    // HAZARD: C serializes plan construction with `g_fftw_plans_mutex`
    // (MVDepan.cpp:1438). Existing Rust `DctHelper::new` does not; keep
    // behavior for now. See TODO in `new`.
    plan: Mutex<R2CPlan32>,
    planinv: Mutex<C2RPlan32>,
}

#[derive(Debug, Clone, Copy)]
struct MotionSample {
    dx: f32,
    dy: f32,
    zoom: f32,
    trust: f32,
}

impl Default for MotionSample {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            zoom: 1.0,
            trust: 0.0,
        }
    }
}

impl<'core> DepanEstimate<'core> {
    pub fn new(
        clip: Node<'core>,
        trust: Option<f64>,
        winx: Option<i64>,
        winy: Option<i64>,
        wleft: Option<i64>,
        wtop: Option<i64>,
        dxmax: Option<i64>,
        dymax: Option<i64>,
        zoommax: Option<f64>,
        stab: Option<f64>,
        pixaspect: Option<f64>,
        info: Option<i64>,
        show: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let trust_limit = trust.unwrap_or(4.0) as f32;
        let winx_in = winx.map_or(0_i64, |v| v);
        let winy_in = winy.map_or(0_i64, |v| v);
        let wleft_in = wleft.unwrap_or(-1);
        let wtop_in = wtop.unwrap_or(-1);
        let dxmax_in = dxmax.unwrap_or(-1);
        let dymax_in = dymax.unwrap_or(-1);
        let zoommax = zoommax.unwrap_or(1.0) as f32;
        let stab = stab.unwrap_or(1.0) as f32;
        let pixaspect = pixaspect.unwrap_or(1.0) as f32;
        let show_info = info.is_some_and(|v| v > 0);
        let show = show.is_some_and(|v| v > 0);
        let fields = fields.is_some_and(|v| v > 0);
        let tff = tff.map(|v| v > 0);

        ensure!(
            (0.0..=100.0).contains(&trust_limit),
            "DepanEstimate: trust must be between 0.0 and 100.0 (inclusive)."
        );
        ensure!(
            pixaspect > 0.0,
            "DepanEstimate: pixaspect must be positive."
        );

        let video_info = clip.info();
        let resolution = match video_info.resolution {
            Property::Constant(r) => r,
            Property::Variable => bail!(
                "DepanEstimate: clip must have constant format and dimensions, it must be YUV or \
                 Gray, and it must be 8..16 bit integer or 32 bit float."
            ),
        };
        let width = resolution.width;
        let height = resolution.height;

        let format = video_info.format;
        let bps = format.bits_per_sample();
        let sample_type = format.sample_type();
        let color_family = format.color_family();

        let format_ok = matches!(color_family, ColorFamily::YUV | ColorFamily::Gray)
            && ((sample_type == SampleType::Integer && (8..=16).contains(&bps))
                || (sample_type == SampleType::Float && bps == 32));
        if !format_ok {
            bail!(
                "DepanEstimate: clip must have constant format and dimensions, it must be YUV or \
                 Gray, and it must be 8..16 bit integer or 32 bit float."
            );
        }

        let pixel_max: u32 = if sample_type == SampleType::Float {
            1
        } else {
            (1_u32 << bps as u32) - 1
        };

        // --- winx auto-sizing (MVDepan.cpp:1356-1386) ---
        let wleft_is_auto = wleft_in < 0;
        let mut wleft_work: usize = if wleft_is_auto { 0 } else { wleft_in as usize };

        let winx_requested = if winx_in < 0 { 0_i64 } else { winx_in };
        ensure!(
            (winx_requested as usize) <= width.saturating_sub(wleft_work),
            "DepanEstimate: winx must not be greater than width-wleft."
        );

        let mut winx_work: usize = if winx_requested == 0 {
            let cap = width.saturating_sub(wleft_work);
            let mut wx = 1_usize;
            for _ in 0..13 {
                if wx.saturating_mul(2) <= cap {
                    wx = wx.saturating_mul(2);
                }
            }
            wx
        } else {
            winx_requested as usize
        };

        #[allow(clippy::float_cmp, reason = "C reference uses exact float equality")]
        let zoom_active = zoommax != 1.0_f32;
        if zoom_active {
            winx_work /= 2;
            if wleft_is_auto {
                wleft_work = width.saturating_sub(winx_work.saturating_mul(2)) / 4;
            }
        } else if wleft_is_auto {
            wleft_work = width.saturating_sub(winx_work) / 2;
        }

        // --- winy auto-sizing (MVDepan.cpp:1388-1411) ---
        let wtop_is_auto = wtop_in < 0;
        let mut wtop_work: usize = if wtop_is_auto { 0 } else { wtop_in as usize };

        let winy_requested = if winy_in < 0 { 0_i64 } else { winy_in };
        ensure!(
            (winy_requested as usize) <= height.saturating_sub(wtop_work),
            "DepanEstimate: winy must not be greater than height-wtop."
        );

        let winy_work: usize = if winy_requested == 0 {
            let cap = height.saturating_sub(wtop_work);
            let mut wy = 1_usize;
            for _ in 0..13 {
                if wy.saturating_mul(2) <= cap {
                    wy = wy.saturating_mul(2);
                }
            }
            wy
        } else {
            winy_requested as usize
        };

        if wtop_is_auto {
            wtop_work = height.saturating_sub(winy_work) / 2;
        }

        // --- dxmax/dymax (MVDepan.cpp:1413-1428) ---
        let dxmax_work: usize = if dxmax_in < 0 {
            winx_work / 4
        } else {
            dxmax_in as usize
        };
        let dymax_work: usize = if dymax_in < 0 {
            winy_work / 4
        } else {
            dymax_in as usize
        };
        ensure!(
            dxmax_work < winx_work / 2,
            "DepanEstimate: dxmax must be less than winx/2."
        );
        ensure!(
            dymax_work < winy_work / 2,
            "DepanEstimate: dymax must be less than winy/2."
        );

        // --- fftsize + FFTW plans (MVDepan.cpp:1431-1442) ---
        let fftsize_complex = winy_work
            .checked_mul(winx_work / 2 + 1)
            .expect("fftsize overflow");
        let fftsize = NonZeroUsize::new(fftsize_complex).expect("fftsize is non-zero");

        // HAZARD: C serializes plan creation with `g_fftw_plans_mutex`.
        // Existing Rust code (DctHelper) does not; keep parity for now.
        let plan = R2CPlan32::aligned(&[winy_work, winx_work], Flag::ESTIMATE)
            .map_err(anyhow::Error::from)?;
        let planinv = C2RPlan32::aligned(&[winy_work, winx_work], Flag::ESTIMATE)
            .map_err(anyhow::Error::from)?;

        let winx_nz = NonZeroUsize::new(winx_work).expect("winx is non-zero");
        let winy_nz = NonZeroUsize::new(winy_work).expect("winy is non-zero");

        Ok(Self {
            clip,
            info: video_info,
            trust_limit,
            winx: winx_nz,
            winy: winy_nz,
            wleft: wleft_work,
            wtop: wtop_work,
            dxmax: dxmax_work,
            dymax: dymax_work,
            zoommax,
            stab,
            pixaspect,
            show_info,
            show,
            fields,
            tff,
            pixel_max,
            fftsize,
            plan: Mutex::new(plan),
            planinv: Mutex::new(planinv),
        })
    }

    /// Computes Stage-2 equivalent motion sample for frame index `k`.
    ///
    /// HAZARD(perf): each call locks shared FFTW plans. Parallel frame workers
    /// serialize on these mutexes.
    fn compute_motion<T: PixelIntOrFloat + AsPrimitive<f32>>(
        &self,
        k: usize,
        src_prev_plane: &[T],
        src_cur_plane: &[T],
        src_pitch_pixels: usize,
        top_field_at_k: bool,
        mut correl_primary_sink: Option<&mut Vec<f32>>,
        mut correl_secondary_sink: Option<&mut Vec<f32>>,
    ) -> Result<MotionSample> {
        if k == 0 {
            return Ok(MotionSample::default());
        }

        let winx = self.winx.get();
        let winy = self.winy.get();
        let fftsize = self.fftsize.get();
        let real_len = winx * winy;

        let mut real_scratch: AlignedVec<f32> = AlignedVec::new(real_len);
        let mut fft_prev: AlignedVec<c32> = AlignedVec::new(fftsize);
        let mut fft_cur: AlignedVec<c32> = AlignedVec::new(fftsize);
        let mut correl: AlignedVec<c32> = AlignedVec::new(fftsize);

        {
            let mut plan = self.plan.lock().expect("plan mutex poisoned");
            get_plane_fft(
                src_prev_plane,
                src_pitch_pixels,
                real_scratch.as_slice_mut(),
                fft_prev.as_slice_mut(),
                winx,
                winy,
                self.wleft,
                self.wtop,
                &mut *plan,
            )?;
            get_plane_fft(
                src_cur_plane,
                src_pitch_pixels,
                real_scratch.as_slice_mut(),
                fft_cur.as_slice_mut(),
                winx,
                winy,
                self.wleft,
                self.wtop,
                &mut *plan,
            )?;
        }

        mult_conj_data2d(
            fft_cur.as_slice(),
            fft_prev.as_slice(),
            correl.as_slice_mut(),
            winx,
            winy,
        );

        {
            let mut planinv = self.planinv.lock().expect("planinv mutex poisoned");
            planinv
                .c2r(correl.as_slice_mut(), real_scratch.as_slice_mut())
                .map_err(anyhow::Error::from)?;
        }

        let MotionVectorResult {
            dx: dx1,
            dy: dy1,
            trust: trust1,
        } = get_motion_vector(
            real_scratch.as_slice(),
            winx,
            winy,
            self.trust_limit,
            self.dxmax,
            self.dymax,
            self.stab,
            self.fields,
            top_field_at_k,
            self.pixaspect,
        );

        if let Some(sink) = correl_primary_sink.as_mut() {
            **sink = real_scratch.as_slice().to_vec();
        }

        #[allow(clippy::float_cmp, reason = "C reference uses exact float equality")]
        let zoom_active = self.zoommax != 1.0;
        if !zoom_active {
            return Ok(MotionSample {
                dx: dx1,
                dy: dy1,
                zoom: 1.0,
                trust: trust1,
            });
        }

        let width = match self.info.resolution {
            Property::Constant(r) => r.width,
            Property::Variable => bail!(
                "DepanEstimate: clip resolution became variable at runtime, but was constant during construction."
            ),
        };
        let winleft2 = self.wleft + width / 2;

        let mut fft_prev2: AlignedVec<c32> = AlignedVec::new(fftsize);
        let mut fft_cur2: AlignedVec<c32> = AlignedVec::new(fftsize);
        let mut correl2: AlignedVec<c32> = AlignedVec::new(fftsize);

        {
            let mut plan = self.plan.lock().expect("plan mutex poisoned");
            get_plane_fft(
                src_prev_plane,
                src_pitch_pixels,
                real_scratch.as_slice_mut(),
                fft_prev2.as_slice_mut(),
                winx,
                winy,
                winleft2,
                self.wtop,
                &mut *plan,
            )?;
            get_plane_fft(
                src_cur_plane,
                src_pitch_pixels,
                real_scratch.as_slice_mut(),
                fft_cur2.as_slice_mut(),
                winx,
                winy,
                winleft2,
                self.wtop,
                &mut *plan,
            )?;
        }

        mult_conj_data2d(
            fft_cur2.as_slice(),
            fft_prev2.as_slice(),
            correl2.as_slice_mut(),
            winx,
            winy,
        );

        {
            let mut planinv = self.planinv.lock().expect("planinv mutex poisoned");
            planinv
                .c2r(correl2.as_slice_mut(), real_scratch.as_slice_mut())
                .map_err(anyhow::Error::from)?;
        }

        let MotionVectorResult {
            dx: dx2,
            dy: dy2,
            trust: trust2,
        } = get_motion_vector(
            real_scratch.as_slice(),
            winx,
            winy,
            self.trust_limit,
            self.dxmax,
            self.dymax,
            self.stab,
            self.fields,
            top_field_at_k,
            self.pixaspect,
        );

        if let Some(sink) = correl_secondary_sink.as_mut() {
            **sink = real_scratch.as_slice().to_vec();
        }

        let zoom = 1.0_f32 + (dx2 - dx1) / ((winleft2 - self.wleft) as f32);
        let trust_combined = trust1.min(trust2);
        #[allow(clippy::float_cmp, reason = "C reference uses exact float equality")]
        let both_nonzero = dx1 != 0.0 && dx2 != 0.0;
        if both_nonzero && (zoom - 1.0).abs() < (self.zoommax - 1.0) {
            Ok(MotionSample {
                dx: f32::midpoint(dx1, dx2),
                dy: f32::midpoint(dy1, dy2),
                zoom,
                trust: trust_combined,
            })
        } else {
            Ok(MotionSample {
                dx: 0.0,
                dy: 0.0,
                zoom: 1.0,
                trust: trust_combined,
            })
        }
    }

    fn get_frame_internal<T: PixelIntOrFloat + NumCast>(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let num_frames = self.info.num_frames;
        let last = num_frames.saturating_sub(1);
        let prev_idx = n.saturating_sub(1);
        let next_idx = (n + 1).min(last);

        let mut sources: BTreeMap<usize, FrameRef<'core>> = BTreeMap::new();
        for idx in [prev_idx.saturating_sub(1), prev_idx, n, next_idx] {
            sources.entry(idx).or_insert_with(|| {
                self.clip
                    .get_frame_filter(context, idx)
                    .expect("requested frame should be present")
            });
        }

        let plane0_for = |idx: usize| -> Result<(&[T], usize)> {
            let frame = sources.get(&idx).expect("frame pre-fetched");
            let stride_pixels = frame.stride(0) / size_of::<T>();
            let plane = plane_with_padding::<T>(frame, 0)?;
            Ok((plane, stride_pixels))
        };

        let top_field_at = |k: usize| -> Result<bool> {
            if !self.fields {
                return Ok(false);
            }
            if let Some(tff) = self.tff {
                return Ok(tff ^ !k.is_multiple_of(2));
            }
            let frame = sources.get(&k).expect("frame pre-fetched");
            match frame.props().get_int("_Field") {
                Ok(v) => Ok(v > 0),
                Err(_) => bail!(
                    "DepanEstimate: _Field property not found in input frame. Therefore, you must pass tff argument."
                ),
            }
        };

        let mut motion_at: [MotionSample; 3] = [MotionSample::default(); 3];
        let mut show_primary: Option<Vec<f32>> = None;
        let mut show_secondary: Option<Vec<f32>> = None;

        for (slot, k) in [prev_idx, n, next_idx].iter().copied().enumerate() {
            let sample = get_dbg_mut(&mut motion_at, slot);
            if k == 0 {
                *sample = MotionSample::default();
                continue;
            }

            let (prev_plane, pitch_pixels) = plane0_for(k - 1)?;
            let (cur_plane, pitch_pixels_cur) = plane0_for(k)?;
            debug_assert_eq!(
                pitch_pixels, pitch_pixels_cur,
                "VS planes within one clip share pitch"
            );

            let top = top_field_at(k)?;
            let capture = self.show && k == n;
            let mut primary_buf = capture.then(Vec::new);
            let mut secondary_buf = capture.then(Vec::new);

            // TODO(perf): cache per-source FFT across three motion computations.
            *sample = self.compute_motion::<T>(
                k,
                prev_plane,
                cur_plane,
                pitch_pixels,
                top,
                primary_buf.as_mut(),
                secondary_buf.as_mut(),
            )?;

            if capture {
                show_primary = primary_buf;
                show_secondary = secondary_buf;
            }
        }

        let mut final_motion = *get_dbg(&motion_at, 1);
        let trust_n = get_dbg(&motion_at, 1).trust;
        let trust_prev = get_dbg(&motion_at, 0).trust;
        let trust_next = get_dbg(&motion_at, 2).trust;
        let threshold = self.trust_limit * 2.0;
        let soft_cmp = |a: f32, b: f32| a < 0.5 * b;

        if n >= 1 && trust_n < threshold && soft_cmp(trust_n, trust_prev) {
            final_motion = MotionSample {
                dx: 0.0,
                dy: 0.0,
                zoom: 1.0,
                trust: trust_n,
            };
        }
        if n + 1 < num_frames && trust_n < threshold && soft_cmp(trust_n, trust_next) {
            final_motion = MotionSample {
                dx: 0.0,
                dy: 0.0,
                zoom: 1.0,
                trust: trust_n,
            };
        }

        let src_n = sources.get(&n).expect("frame n pre-fetched");
        let mut dst = FrameRefMut::copy_of(core, src_n);
        drop(sources);

        if self.show {
            let winx = self.winx.get();
            let winy = self.winy.get();
            let stride_pixels = dst.stride(0) / size_of::<T>();
            let plane0 = plane_with_padding_mut::<T>(&mut dst, 0)?;

            if let Some(primary) = &show_primary {
                showcorrelation::<T>(
                    primary,
                    winx,
                    winy,
                    plane0,
                    stride_pixels,
                    self.wleft,
                    self.wtop,
                    self.pixel_max,
                );
            }

            #[allow(clippy::float_cmp, reason = "C reference uses exact float equality")]
            let zoom_active = self.zoommax != 1.0;
            if zoom_active && let Some(secondary) = &show_secondary {
                let width = match self.info.resolution {
                    Property::Constant(r) => r.width,
                    Property::Variable => {
                        bail!("DepanEstimate: resolution became variable at runtime.")
                    }
                };
                let winleft2 = self.wleft + width / 2;
                showcorrelation::<T>(
                    secondary,
                    winx,
                    winy,
                    plane0,
                    stride_pixels,
                    winleft2,
                    self.wtop,
                    self.pixel_max,
                );
            }
        }

        let mut props = dst.props_mut();
        props.set_float("Depan_dx", final_motion.dx as f64)?;
        props.set_float("Depan_dy", final_motion.dy as f64)?;
        props.set_float("Depan_zoom", final_motion.zoom as f64)?;
        props.set_float("Depan_rot", 0.0)?;

        if self.show_info {
            let info = format!(
                "fn={n} dx={:.2} dy={:.2} zoom={:.5} trust={:.2}",
                final_motion.dx, final_motion.dy, final_motion.zoom, trust_n,
            );
            props.set_data("DepanEstimate_info", info.as_bytes())?;
        }

        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for DepanEstimate<'core> {
    fn video_info(&self, _api: API, _core: CoreRef<'core>) -> Vec<VideoInfo<'core>> {
        vec![self.info]
    }

    fn get_frame_initial(
        &self,
        _api: API,
        _core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<Option<FrameRef<'core>>> {
        let num_frames = self.info.num_frames;
        let last = num_frames.saturating_sub(1);
        let prev_idx = n.saturating_sub(1);
        let next_idx = (n + 1).min(last);

        let mut needed = [prev_idx.saturating_sub(1), prev_idx, n, next_idx];
        needed.sort_unstable();

        let mut last_requested: Option<usize> = None;
        for idx in needed {
            if Some(idx) == last_requested {
                continue;
            }
            self.clip.request_frame_filter(context, idx);
            last_requested = Some(idx);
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
        crate::trace_support::with_trace(|| match self.info.format.sample_type() {
            SampleType::Float => match self.info.format.bytes_per_sample() {
                4 => self.get_frame_internal::<f32>(core, context, n),
                _ => bail!("DepanEstimate: does not support float clips outside of 32 bits"),
            },
            SampleType::Integer => match self.info.format.bytes_per_sample() {
                1 => self.get_frame_internal::<u8>(core, context, n),
                2 => self.get_frame_internal::<u16>(core, context, n),
                _ => bail!("DepanEstimate: does not support integer clips greater than 16 bits"),
            },
        })
    }
}
