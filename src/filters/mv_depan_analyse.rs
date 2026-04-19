mod transform;

#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};
use vapoursynth::{
    core::CoreRef,
    frame::{FrameRef, FrameRefMut},
    node::Node,
    plugins::{Filter, FrameContext},
    prelude::{API, Property},
    video_info::VideoInfo,
};

use crate::{
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2},
    util::{get_dbg, get_dbg_mut, plane_with_padding},
};

use self::transform::{
    inverse_transform, reject_bad_blocks, set_null, transform_to_motion, transform_update,
};

pub struct DepanAnalyse<'core> {
    clip: Node<'core>,
    info: VideoInfo<'core>,
    vectors: Node<'core>,
    vectors_data: MVAnalysisData,
    mask: Option<Node<'core>>,
    zoom: bool,
    rot: bool,
    pixaspect: f64,
    error: f64,
    show_info: bool,
    wrong: f64,
    zerow: f64,
    thscd1: u64,
    thscd2: u64,
    fields: bool,
    tff: Option<bool>,
}

impl<'core> DepanAnalyse<'core> {
    pub fn new(
        clip: Node<'core>,
        vectors: Node<'core>,
        mask: Option<Node<'core>>,
        zoom: Option<i64>,
        rot: Option<i64>,
        pixaspect: Option<f64>,
        error: Option<f64>,
        info: Option<i64>,
        wrong: Option<f64>,
        zerow: Option<f64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Self> {
        let zoom = zoom.is_none_or(|value| value > 0);
        let rot = rot.is_none_or(|value| value > 0);
        let pixaspect = pixaspect.unwrap_or(1.0);
        let error = error.unwrap_or(15.0);
        let show_info = info.is_some_and(|value| value > 0);
        let wrong = wrong.unwrap_or(10.0);
        let zerow = zerow.unwrap_or(0.05);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);
        let fields = fields.is_some_and(|value| value > 0);
        let tff = tff.map(|value| value > 0);

        ensure!(pixaspect > 0.0, "DepanAnalyse: pixaspect must be positive.");

        let info = clip.info();
        let clip_resolution = match info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => {
                bail!("DepanAnalyse: clip must have constant format and dimensions.")
            }
        };

        ensure!(
            info.num_frames <= vectors.info().num_frames,
            "DepanAnalyse: vectors must have at least as many frames as clip.",
        );

        if let Some(mask_node) = mask.as_ref() {
            let mask_info = mask_node.info();
            ensure!(
                info.num_frames <= mask_info.num_frames,
                "DepanAnalyse: mask must have at least as many frames as clip.",
            );

            let mask_resolution = match mask_info.resolution {
                Property::Constant(resolution) => resolution,
                Property::Variable => bail!(
                    "DepanAnalyse: mask must have constant format, the same dimensions as clip, and no more than 8 bits per sample.",
                ),
            };

            ensure!(
                mask_resolution.width == clip_resolution.width
                    && mask_resolution.height == clip_resolution.height
                    && mask_info.format.bits_per_sample() <= 8,
                "DepanAnalyse: mask must have constant format, the same dimensions as clip, and no more than 8 bits per sample.",
            );
        }

        let vectors_data = MVAnalysisData::from_vector_clip(&vectors, "DepanAnalyse", "vectors")?;
        vectors_data.scale_thscd(&mut thscd1, &mut thscd2, "DepanAnalyse")?;
        ensure!(
            vectors_data.delta_frame == 1,
            "DepanAnalyse: vectors clip must be created with delta=1.",
        );

        Ok(Self {
            clip,
            info,
            vectors,
            vectors_data,
            mask,
            zoom,
            rot,
            pixaspect,
            error,
            show_info,
            wrong,
            zerow,
            thscd1,
            thscd2,
            fields,
            tff,
        })
    }

    /// Extracts plane 0 of an 8-bit mask frame into a row-packed `Vec<u8>`.
    ///
    /// ASSUMPTION: the constructor has already validated the mask is 8-bit and
    /// has the same dimensions as the clip, so `width * height` is safe.
    fn read_mask_plane(frame: &FrameRef<'_>, width: usize, height: usize) -> Result<Vec<u8>> {
        let pixels = plane_with_padding::<u8>(frame, 0)?;
        // frame.stride(0) is the byte stride; for u8 this equals the pixel stride.
        let pixel_stride = frame.stride(0);
        let mut out = Vec::with_capacity(width * height);
        for row in 0..height {
            let start = row * pixel_stride;
            out.extend_from_slice(get_dbg(pixels, start..start + width));
        }
        Ok(out)
    }

    fn get_frame_internal(
        &self,
        core: CoreRef<'core>,
        context: FrameContext,
        n: usize,
    ) -> Result<FrameRef<'core>> {
        let nblk_x = self.vectors_data.blk_x.get();
        let nblk_y = self.vectors_data.blk_y.get();
        let blk_size_x = self.vectors_data.blk_size_x.get();
        let blk_size_y = self.vectors_data.blk_size_y.get();
        let width = self.vectors_data.width.get();
        let height = self.vectors_data.height.get();
        let n_pel = self.vectors_data.pel as i32;
        let n_fields = if self.fields { 2_f32 } else { 1_f32 };
        let pixaspect_fields = (self.pixaspect / n_fields as f64) as f32;
        let backward = self.vectors_data.is_backward;

        // Step 1: Acquire source frame and copy it to the output frame.
        let src = self
            .clip
            .get_frame_filter(context, n)
            .expect("clip frame should exist");

        // Step 2: Read _Field early (before dropping src) if field correction needed.
        let top_field: Option<bool> = if self.fields {
            let field_from_prop = src.props().get_int("_Field").ok().map(|f| f > 0);
            let top = if let Some(tff) = self.tff {
                // tff override takes priority; mirror C: `d->tff ^ (n % 2)`.
                tff ^ !n.is_multiple_of(2)
            } else {
                match field_from_prop {
                    Some(f) => f,
                    None => bail!(
                        "DepanAnalyse: _Field property not found in input frame. \
                         Therefore, you must pass tff argument."
                    ),
                }
            };
            Some(top)
        } else {
            None
        };

        // Step 3: Copy frame (passthrough with new props).
        let mut dst = FrameRefMut::copy_of(core, &src);
        drop(src);

        // Step 4: Extract mask pixels (owned Vec) before running the algorithm.
        let mask_pixels: Option<Vec<u8>> = if let Some(mask_node) = self.mask.as_ref() {
            let mask_frame = mask_node
                .get_frame_filter(context, n)
                .expect("mask frame should exist");
            let pixels = Self::read_mask_plane(&mask_frame, width, height)?;
            drop(mask_frame);
            Some(pixels)
        } else {
            None
        };

        // Step 5: Decode motion vectors via FakeGroupOfPlanes.
        // RATIONALE: backward vectors use the previous frame's displacement;
        // forward vectors use the current frame's displacement (C lines 243-244).
        let n_frame_mv = if backward { n.saturating_sub(1) } else { n };
        let mvn = self
            .vectors
            .get_frame_filter(context, n_frame_mv)
            .expect("vectors frame should exist");
        let mut fake_gop = FakeGroupOfPlanes::new(&self.vectors_data);
        fake_gop.update(mvn.props().get_data(PROP_VECTORS)?)?;
        drop(mvn);

        // Step 6: Allocate per-block working arrays.
        let num_blocks = nblk_x * nblk_y;
        let mut block_dx = vec![0.0_f32; num_blocks];
        let mut block_dy = vec![0.0_f32; num_blocks];
        let mut block_sad = vec![0_i64; num_blocks];
        let mut block_x = vec![0_i32; num_blocks];
        let mut block_y = vec![0_i32; num_blocks];
        let mut block_weight = vec![0.0_f32; num_blocks];
        let mut block_weight_mask = vec![0.0_f32; num_blocks];

        let mut tr = set_null();
        // INVARIANT: error_cur starts at 2× the threshold so that if the GOF is
        // unusable (scene change) we correctly fall through to the zero-motion path.
        let mut error_cur = (self.error as f32) * 2.0;
        let mut iter: usize = 0;

        // Step 7: Run fitting algorithm only when the GOP is usable (no scene change).
        if fake_gop.is_usable(self.thscd1, self.thscd2) {
            // Sub-pel scale factor: integer vector units → pixel units.
            let d_pel = 1.0_f32 / n_pel as f32;

            // Fill block arrays from decoded motion vectors.
            for j in 0..nblk_y {
                for i in 0..nblk_x {
                    let nb = j * nblk_x + i;
                    let fbd = fake_gop.get_block(0, nb);

                    *get_dbg_mut(&mut block_dx, nb) = fbd.vector.x as f32 * d_pel;
                    *get_dbg_mut(&mut block_dy, nb) = fbd.vector.y as f32 * d_pel;
                    *get_dbg_mut(&mut block_sad, nb) = fbd.vector.sad;

                    // Block centre position in pixels.
                    let bx = fbd.x + (blk_size_x / 2) as i32;
                    let by = fbd.y + (blk_size_y / 2) as i32;
                    *get_dbg_mut(&mut block_x, nb) = bx;
                    *get_dbg_mut(&mut block_y, nb) = by;

                    // Mask weight: read 8-bit mask pixel at block centre if available.
                    // RATIONALE: bx/by could in theory be out of clip bounds for
                    // edge blocks; guard here mirrors C's bounds check (line 309).
                    let mask_w = mask_pixels.as_ref().map_or(1.0, |mp| {
                        if bx >= 0 && by >= 0 && (bx as usize) < width && (by as usize) < height {
                            *get_dbg(mp, by as usize * width + bx as usize) as f32
                        } else {
                            1.0
                        }
                    });
                    *get_dbg_mut(&mut block_weight_mask, nb) = mask_w;
                    *get_dbg_mut(&mut block_weight, nb) = mask_w;
                }
            }

            // RATIONALE: when a mask is provided `ignoredBorder = 0` (C line 322);
            // otherwise 4 border rows/columns are excluded to reduce edge artefacts.
            let ignored_border = if mask_pixels.is_some() { 0 } else { 4 };

            // Stage 1: translation-only warmup (5 iterations, no zoom/rot).
            for _ in 0..5 {
                error_cur = transform_update(
                    &mut tr,
                    &block_dx,
                    &block_dy,
                    &block_x,
                    &block_y,
                    &block_weight,
                    nblk_x,
                    nblk_y,
                    0.3, // fixed safety for warmup
                    false,
                    false,
                    pixaspect_fields,
                );
                reject_bad_blocks(
                    &tr,
                    &block_dx,
                    &block_dy,
                    &block_sad,
                    &block_x,
                    &block_y,
                    &mut block_weight,
                    nblk_x,
                    nblk_y,
                    self.wrong as f32,
                    1000.0,
                    self.thscd1,
                    self.zerow as f32,
                    &block_weight_mask,
                    ignored_border,
                );
                iter += 1;
            }

            // Stage 2: full fitting with zoom/rot (up to 100 total iterations).
            let error_dif = 0.01_f32;
            while iter < 100 {
                let safety = if iter < 8 {
                    0.3
                } else if iter < 10 {
                    0.6
                } else {
                    1.0
                };
                let error_prev = error_cur;
                error_cur = transform_update(
                    &mut tr,
                    &block_dx,
                    &block_dy,
                    &block_x,
                    &block_y,
                    &block_weight,
                    nblk_x,
                    nblk_y,
                    safety,
                    self.zoom,
                    self.rot,
                    pixaspect_fields,
                );
                // RATIONALE: break BEFORE iter += 1 (mirrors C `for` loop semantics:
                // `break` skips the loop increment, so `iter` records the iteration
                // where convergence was detected).
                if (error_prev - error_cur) < error_dif * 0.5 && iter > 9 {
                    break;
                }
                if error_cur < error_dif {
                    break;
                }
                let global_dif = error_cur * 2.0;
                reject_bad_blocks(
                    &tr,
                    &block_dx,
                    &block_dy,
                    &block_sad,
                    &block_x,
                    &block_y,
                    &mut block_weight,
                    nblk_x,
                    nblk_y,
                    self.wrong as f32,
                    global_dif,
                    self.thscd1,
                    self.zerow as f32,
                    &block_weight_mask,
                    ignored_border,
                );
                iter += 1;
            }
        }

        // Step 8: Convert fitted transform to motion scalars.
        let xcenter = width as f32 / 2.0;
        let ycenter = height as f32 / 2.0;

        let mut motionx = 0.0_f32;
        let mut motiony = 0.0_f32;
        let mut motionrot = 0.0_f32;
        let mut motionzoom = 1.0_f32;

        if error_cur < self.error as f32 {
            let (dx, dy, rot, zoom) = if backward {
                let trinv = inverse_transform(&tr);
                transform_to_motion(&trinv, false, xcenter, ycenter, pixaspect_fields)
            } else {
                transform_to_motion(&tr, true, xcenter, ycenter, pixaspect_fields)
            };
            motionx = dx;
            motiony = dy;
            motionrot = rot;
            motionzoom = zoom;

            // Field-based vertical correction.
            if let Some(top) = top_field {
                // RATIONALE: C code does `yadd = (top ? 0.5 : -0.5) * 2`.
                // The factor 2 scales dy for fieldbased frames (C comment line 390).
                // This simplifies to ±1.0.
                motiony += if top { 1.0_f32 } else { -1.0_f32 };
            }

            // RATIONALE: When `|motionx| < 0.01` the value is indistinguishable
            // from the zero used as a scene-change sentinel.  C resets it to a
            // small non-zero value via `rand()`; we use the deterministic constant
            // `0.011` to keep results reproducible across runs.
            if motionx.abs() < 0.01 {
                motionx = 0.011;
            }
        }

        // Step 9: Write output frame properties.
        let mut dest_props = dst.props_mut();
        dest_props.set_float("Depan_dx", motionx as f64)?;
        dest_props.set_float("Depan_dy", motiony as f64)?;
        dest_props.set_float("Depan_zoom", motionzoom as f64)?;
        dest_props.set_float("Depan_rot", motionrot as f64)?;

        if self.show_info {
            let info = format!(
                "fn={n} iter={iter} error={error_cur:.3} dx={motionx:.2} dy={motiony:.2} rot={motionrot:.3} zoom={motionzoom:.5}"
            );
            dest_props.set_data("DepanAnalyse_info", info.as_bytes())?;
        }

        Ok(dst.into())
    }
}

impl<'core> Filter<'core> for DepanAnalyse<'core> {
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
        // RATIONALE: backward vectors use the previous frame (n-1); forward use
        // the current frame (n). Mirrors C arInitial branch (MVDepan.cpp line 243).
        let n_frame_mv = if self.vectors_data.is_backward {
            n.saturating_sub(1)
        } else {
            n
        };
        self.vectors.request_frame_filter(context, n_frame_mv);
        self.clip.request_frame_filter(context, n);
        if let Some(mask) = self.mask.as_ref() {
            mask.request_frame_filter(context, n);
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
        // No pixel-type dispatch: DepanAnalyse only reads the 8-bit mask plane
        // (validated in the constructor) and frame metadata, never clip pixels.
        self.get_frame_internal(core, context, n)
    }
}
