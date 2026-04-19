#![allow(dead_code)]

use std::fmt::Write;

#[derive(Debug, Clone)]
pub struct TestClipConfig {
    pub width: usize,
    pub height: usize,
    pub format: &'static str, // e.g., "vs.YUV420P8"
    pub length: usize,
    pub content_type: ClipContentType,
}

#[derive(Debug, Clone)]
pub enum ClipContentType {
    Blank,
    Gradient,
    Checkerboard,
    MovingBox { speed_x: i32, speed_y: i32 },
    Noise { seed: u64 },
}

impl ClipContentType {
    fn to_script(&self) -> String {
        match self {
            Self::Blank => String::new(),
            Self::Gradient => {
                // Generate gradient pattern using std.Expr
                // Use a simple gradient based on x coordinate
                String::new() // Just use blank for now - gradient requires more complex setup
            }
            Self::Checkerboard => {
                // Generate checkerboard pattern
                String::new() // Just use blank for now
            }
            Self::MovingBox { speed_x, speed_y } => {
                // Create a simple pattern with motion by shifting frame content
                // This creates detectable motion for the motion estimation algorithms
                format!(
                    r#"
# Create a base clip with a simple pattern (white center on black background)
import vapoursynth as vs
box_size = min(clip.width, clip.height) // 4
border_h = (clip.width - box_size) // 2
border_v = (clip.height - box_size) // 2

# Create white box in center
base = core.std.BlankClip(clip, color=[0, 128, 128])  # Black background
box = core.std.BlankClip(clip, width=box_size, height=box_size, color=[255, 128, 128])  # White box
box_bordered = core.std.AddBorders(box, left=border_h, right=border_h, top=border_v, bottom=border_v, color=[0, 128, 128])

# Shift the pattern per frame to create motion
def shift_clip(n):
    # Ensure shifts are mod 2 for YUV420 chroma alignment
    shift_x = ((n * {speed_x}) % (clip.width - box_size)) & ~1
    shift_y = ((n * {speed_y}) % (clip.height - box_size)) & ~1
    if shift_x == 0 and shift_y == 0:
        return box_bordered
    # Shift by cropping and adding borders
    cropped = core.std.Crop(box_bordered, left=shift_x, top=shift_y, right=0, bottom=0)
    shifted = core.std.AddBorders(cropped, left=0, top=0, right=shift_x, bottom=shift_y, color=[0, 128, 128])
    return shifted

clip = core.std.FrameEval(clip, shift_clip)
"#
                )
            }
            Self::Noise { seed } => {
                format!(
                    r#"
clip = core.grain.Add(clip, var={seed}, constant=True)
"#
                )
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FilterParams {
    pub hpad: Option<i64>,
    pub vpad: Option<i64>,
    pub pel: Option<i64>,
    pub levels: Option<i64>,
    pub chroma: Option<i64>,
    pub sharp: Option<i64>,
    pub rfilter: Option<i64>,
    // Analyse params
    pub blksize: Option<i64>,
    pub blksizev: Option<i64>,
    pub search: Option<i64>,
    pub searchparam: Option<i64>,
    pub pelsearch: Option<i64>,
    pub isb: Option<i64>,
    pub lambda: Option<i64>,
    pub chroma_analyse: Option<i64>,
    pub delta: Option<i64>,
    pub truemotion: Option<i64>,
    pub lsad: Option<i64>,
    pub plevel: Option<i64>,
    pub global_motion: Option<i64>,
    pub pnew: Option<i64>,
    pub pzero: Option<i64>,
    pub pglobal: Option<i64>,
    pub overlap: Option<i64>,
    pub overlapv: Option<i64>,
    pub divide: Option<i64>,
    pub badsad: Option<i64>,
    pub badrange: Option<i64>,
    pub meander: Option<i64>,
    pub trymany: Option<i64>,
    pub fields: Option<i64>,
    pub tff: Option<i64>,
    pub search_coarse: Option<i64>,
    pub dct: Option<i64>,
    // Recalculate params
    pub thsad: Option<i64>,
    pub smooth: Option<i64>,
    // Degrain params
    pub thsadc: Option<i64>,
    pub plane: Option<i64>,
    pub limit: Option<i64>,
    pub limitc: Option<i64>,
    // Compensate params
    pub scbehavior: Option<i64>,
    pub mode: Option<i64>,
    // FlowFPS / FlowInter / Mask shared params
    pub num: Option<i64>,
    pub den: Option<i64>,
    pub mask: Option<i64>,
    pub ml: Option<f64>,
    pub gamma: Option<f64>,
    pub kind: Option<i64>,
    pub ysc: Option<i64>,
    pub time: Option<f64>,
    pub blend: Option<i64>,
    pub thscd1: Option<i64>,
    pub thscd2: Option<i64>,
    pub info: Option<i64>,
    // DepanAnalyse params
    pub zoom: Option<i64>,
    pub rot: Option<i64>,
    pub pixaspect: Option<f64>,
    pub error: Option<f64>,
    pub wrong: Option<f64>,
    pub zerow: Option<f64>,
    // FlowBlur params
    pub blur: Option<f64>,
    pub prec: Option<i64>,
    pub opt: Option<i64>,
    // DepanEstimate params
    pub trust: Option<f64>,
    pub winx: Option<i64>,
    pub winy: Option<i64>,
    pub wleft: Option<i64>,
    pub wtop: Option<i64>,
    pub dxmax: Option<i64>,
    pub dymax: Option<i64>,
    pub zoommax: Option<f64>,
    pub stab: Option<f64>,
    pub show: Option<i64>,
}

impl FilterParams {
    pub fn to_kwargs(&self) -> String {
        let mut parts = Vec::new();

        // Super params
        if let Some(v) = self.hpad {
            parts.push(format!("hpad={}", v));
        }
        if let Some(v) = self.vpad {
            parts.push(format!("vpad={}", v));
        }
        if let Some(v) = self.pel {
            parts.push(format!("pel={}", v));
        }
        if let Some(v) = self.levels {
            parts.push(format!("levels={}", v));
        }
        if let Some(v) = self.chroma {
            parts.push(format!("chroma={}", v));
        }
        if let Some(v) = self.sharp {
            parts.push(format!("sharp={}", v));
        }
        if let Some(v) = self.rfilter {
            parts.push(format!("rfilter={}", v));
        }

        // Analyse params
        if let Some(v) = self.blksize {
            parts.push(format!("blksize={}", v));
        }
        if let Some(v) = self.blksizev {
            parts.push(format!("blksizev={}", v));
        }
        if let Some(v) = self.search {
            parts.push(format!("search={}", v));
        }
        if let Some(v) = self.searchparam {
            parts.push(format!("searchparam={}", v));
        }
        if let Some(v) = self.pelsearch {
            parts.push(format!("pelsearch={}", v));
        }
        if let Some(v) = self.isb {
            parts.push(format!("isb={}", v));
        }
        if let Some(v) = self.lambda {
            parts.push(format!("lambda={}", v));
        }
        if let Some(v) = self.chroma_analyse {
            parts.push(format!("chroma={}", v));
        }
        if let Some(v) = self.delta {
            parts.push(format!("delta={}", v));
        }
        if let Some(v) = self.truemotion {
            parts.push(format!("truemotion={}", v));
        }
        if let Some(v) = self.lsad {
            parts.push(format!("lsad={}", v));
        }
        if let Some(v) = self.plevel {
            parts.push(format!("plevel={}", v));
        }
        if let Some(v) = self.global_motion {
            parts.push(format!("global={}", v));
        }
        if let Some(v) = self.pnew {
            parts.push(format!("pnew={}", v));
        }
        if let Some(v) = self.pzero {
            parts.push(format!("pzero={}", v));
        }
        if let Some(v) = self.pglobal {
            parts.push(format!("pglobal={}", v));
        }
        if let Some(v) = self.overlap {
            parts.push(format!("overlap={}", v));
        }
        if let Some(v) = self.overlapv {
            parts.push(format!("overlapv={}", v));
        }
        if let Some(v) = self.divide {
            parts.push(format!("divide={}", v));
        }
        if let Some(v) = self.badsad {
            parts.push(format!("badsad={}", v));
        }
        if let Some(v) = self.badrange {
            parts.push(format!("badrange={}", v));
        }
        if let Some(v) = self.meander {
            parts.push(format!("meander={}", v));
        }
        if let Some(v) = self.trymany {
            parts.push(format!("trymany={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }
        if let Some(v) = self.search_coarse {
            parts.push(format!("search_coarse={}", v));
        }
        if let Some(v) = self.dct {
            parts.push(format!("dct={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for Recalculate filter
    /// Includes: thsad, smooth, blksize, blksizev, search, searchparam, lambda,
    /// chroma, truemotion, pnew, overlap, overlapv, divide, meander, fields, tff, dct
    pub fn to_recalculate_kwargs(&self) -> String {
        let mut parts = Vec::new();

        // Recalculate-specific params
        if let Some(v) = self.thsad {
            parts.push(format!("thsad={}", v));
        }
        if let Some(v) = self.smooth {
            parts.push(format!("smooth={}", v));
        }

        // Shared params with Analyse
        if let Some(v) = self.blksize {
            parts.push(format!("blksize={}", v));
        }
        if let Some(v) = self.blksizev {
            parts.push(format!("blksizev={}", v));
        }
        if let Some(v) = self.search {
            parts.push(format!("search={}", v));
        }
        if let Some(v) = self.searchparam {
            parts.push(format!("searchparam={}", v));
        }
        if let Some(v) = self.lambda {
            parts.push(format!("lambda={}", v));
        }
        if let Some(v) = self.chroma_analyse {
            parts.push(format!("chroma={}", v));
        }
        if let Some(v) = self.truemotion {
            parts.push(format!("truemotion={}", v));
        }
        if let Some(v) = self.pnew {
            parts.push(format!("pnew={}", v));
        }
        if let Some(v) = self.overlap {
            parts.push(format!("overlap={}", v));
        }
        if let Some(v) = self.overlapv {
            parts.push(format!("overlapv={}", v));
        }
        if let Some(v) = self.divide {
            parts.push(format!("divide={}", v));
        }
        if let Some(v) = self.meander {
            parts.push(format!("meander={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }
        if let Some(v) = self.dct {
            parts.push(format!("dct={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for Compensate filter.
    /// Includes: scbehavior, thsad, fields, time, thscd1, thscd2, tff
    pub fn to_compensate_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.scbehavior {
            parts.push(format!("scbehavior={}", v));
        }
        if let Some(v) = self.thsad {
            parts.push(format!("thsad={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.time {
            parts.push(format!("time={:?}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for Flow filter.
    /// Includes: time, mode, fields, thscd1, thscd2, tff
    pub fn to_flow_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.time {
            parts.push(format!("time={:?}", v));
        }
        if let Some(v) = self.mode {
            parts.push(format!("mode={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for FlowBlur filter.
    /// Includes: blur, prec, thscd1, thscd2, opt
    pub fn to_flow_blur_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.blur {
            parts.push(format!("blur={:?}", v));
        }
        if let Some(v) = self.prec {
            parts.push(format!("prec={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.opt {
            parts.push(format!("opt={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for FlowInter filter.
    /// Includes: time, ml, blend, thscd1, thscd2, opt
    pub fn to_flow_inter_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.time {
            parts.push(format!("time={:?}", v));
        }
        if let Some(v) = self.ml {
            parts.push(format!("ml={:?}", v));
        }
        if let Some(v) = self.blend {
            parts.push(format!("blend={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.opt {
            parts.push(format!("opt={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for FlowFPS filter.
    /// Includes: num, den, mask, ml, blend, thscd1, thscd2, opt
    pub fn to_flow_fps_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.num {
            parts.push(format!("num={}", v));
        }
        if let Some(v) = self.den {
            parts.push(format!("den={}", v));
        }
        if let Some(v) = self.mask {
            parts.push(format!("mask={}", v));
        }
        if let Some(v) = self.ml {
            parts.push(format!("ml={:?}", v));
        }
        if let Some(v) = self.blend {
            parts.push(format!("blend={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.opt {
            parts.push(format!("opt={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for BlockFPS filter.
    /// Includes: num, den, mode, ml, blend, thscd1, thscd2, opt
    pub fn to_block_fps_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.num {
            parts.push(format!("num={}", v));
        }
        if let Some(v) = self.den {
            parts.push(format!("den={}", v));
        }
        if let Some(v) = self.mode {
            parts.push(format!("mode={}", v));
        }
        if let Some(v) = self.ml {
            parts.push(format!("ml={:?}", v));
        }
        if let Some(v) = self.blend {
            parts.push(format!("blend={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.opt {
            parts.push(format!("opt={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for Mask filter.
    /// Includes: ml, gamma, kind, time, ysc, thscd1, thscd2
    pub fn to_mask_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.ml {
            parts.push(format!("ml={:?}", v));
        }
        if let Some(v) = self.gamma {
            parts.push(format!("gamma={:?}", v));
        }
        if let Some(v) = self.kind {
            parts.push(format!("kind={}", v));
        }
        if let Some(v) = self.time {
            parts.push(format!("time={:?}", v));
        }
        if let Some(v) = self.ysc {
            parts.push(format!("ysc={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for SCDetection filter.
    /// Includes: thscd1, thscd2
    pub fn to_sc_detection_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for DepanAnalyse filter.
    /// Includes: zoom, rot, pixaspect, error, wrong, zerow, thscd1, thscd2, fields, tff
    pub fn to_depan_analyse_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.zoom {
            parts.push(format!("zoom={}", v));
        }
        if let Some(v) = self.rot {
            parts.push(format!("rot={}", v));
        }
        if let Some(v) = self.pixaspect {
            parts.push(format!("pixaspect={:?}", v));
        }
        if let Some(v) = self.error {
            parts.push(format!("error={:?}", v));
        }
        if let Some(v) = self.wrong {
            parts.push(format!("wrong={:?}", v));
        }
        if let Some(v) = self.zerow {
            parts.push(format!("zerow={:?}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for DepanEstimate filter.
    /// Includes: trust, winx, winy, wleft, wtop, dxmax, dymax, zoommax, stab,
    /// pixaspect, info, show, fields, tff
    pub fn to_depan_estimate_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.trust {
            parts.push(format!("trust={:?}", v));
        }
        if let Some(v) = self.winx {
            parts.push(format!("winx={}", v));
        }
        if let Some(v) = self.winy {
            parts.push(format!("winy={}", v));
        }
        if let Some(v) = self.wleft {
            parts.push(format!("wleft={}", v));
        }
        if let Some(v) = self.wtop {
            parts.push(format!("wtop={}", v));
        }
        if let Some(v) = self.dxmax {
            parts.push(format!("dxmax={}", v));
        }
        if let Some(v) = self.dymax {
            parts.push(format!("dymax={}", v));
        }
        if let Some(v) = self.zoommax {
            parts.push(format!("zoommax={:?}", v));
        }
        if let Some(v) = self.stab {
            parts.push(format!("stab={:?}", v));
        }
        if let Some(v) = self.pixaspect {
            parts.push(format!("pixaspect={:?}", v));
        }
        if let Some(v) = self.info {
            parts.push(format!("info={}", v));
        }
        if let Some(v) = self.show {
            parts.push(format!("show={}", v));
        }
        if let Some(v) = self.fields {
            parts.push(format!("fields={}", v));
        }
        if let Some(v) = self.tff {
            parts.push(format!("tff={}", v));
        }

        parts.join(", ")
    }

    /// Generate kwargs for Degrain filters.
    /// Includes: thsad, thsadc, plane, limit, limitc, thscd1, thscd2
    pub fn to_degrain_kwargs(&self) -> String {
        let mut parts = Vec::new();

        if let Some(v) = self.thsad {
            parts.push(format!("thsad={}", v));
        }
        if let Some(v) = self.thsadc {
            parts.push(format!("thsadc={}", v));
        }
        if let Some(v) = self.plane {
            parts.push(format!("plane={}", v));
        }
        if let Some(v) = self.limit {
            parts.push(format!("limit={}", v));
        }
        if let Some(v) = self.limitc {
            parts.push(format!("limitc={}", v));
        }
        if let Some(v) = self.thscd1 {
            parts.push(format!("thscd1={}", v));
        }
        if let Some(v) = self.thscd2 {
            parts.push(format!("thscd2={}", v));
        }

        parts.join(", ")
    }
}

pub fn generate_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: Option<&FilterParams>,
) -> String {
    let mut script = format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={}, height={}, format={}, length={})
{}

# Apply C MVTools
c_super = core.mv.Super(clip{})
"#,
        clip_config.width,
        clip_config.height,
        clip_config.format,
        clip_config.length,
        clip_config.content_type.to_script(),
        if !super_params.to_kwargs().is_empty() {
            format!(", {}", super_params.to_kwargs())
        } else {
            String::new()
        }
    );

    if let Some(analyse) = analyse_params {
        writeln!(
            &mut script,
            "c_vectors = core.mv.Analyse(c_super{})",
            if !analyse.to_kwargs().is_empty() {
                format!(", {}", analyse.to_kwargs())
            } else {
                String::new()
            }
        )
        .unwrap();
    }

    write!(
        &mut script,
        r#"
# Apply Rust ZoomVTools
r_super = core.zoomv.Super(clip{})
"#,
        if !super_params.to_kwargs().is_empty() {
            format!(", {}", super_params.to_kwargs())
        } else {
            String::new()
        }
    )
    .unwrap();

    if let Some(analyse) = analyse_params {
        writeln!(
            &mut script,
            "r_vectors = core.zoomv.Analyse(r_super{})",
            if !analyse.to_kwargs().is_empty() {
                format!(", {}", analyse.to_kwargs())
            } else {
                String::new()
            }
        )
        .unwrap();
        script.push_str("c_vectors.set_output(0)\nr_vectors.set_output(1)\n");
    } else {
        script.push_str("c_super.set_output(0)\nr_super.set_output(1)\n");
    }

    script
}

/// Generate a comparison script for Recalculate filter testing.
/// This generates Super + Analyse (with default params) for both C and Rust,
/// then applies Recalculate with the given params.
pub fn generate_recalculate_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    recalculate_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let recalc_kwargs = if !recalculate_params.to_recalculate_kwargs().is_empty() {
        format!(", {}", recalculate_params.to_recalculate_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> Recalculate
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super)
c_recalc = core.mv.Recalculate(c_super, c_vectors{recalc_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> Recalculate
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super)
r_recalc = core.zoomv.Recalculate(r_super, r_vectors{recalc_kwargs})

c_recalc.set_output(0)
r_recalc.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        recalc_kwargs = recalc_kwargs,
    )
}

/// Generate a comparison script for Compensate filter testing.
/// This generates Super + Analyse for both C and Rust, then applies Compensate.
pub fn generate_compensate_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    compensate_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let compensate_kwargs = if !compensate_params.to_compensate_kwargs().is_empty() {
        format!(", {}", compensate_params.to_compensate_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> Compensate
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super{analyse_kwargs})
c_comp = core.mv.Compensate(clip, c_super, c_vectors{compensate_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> Compensate
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super{analyse_kwargs})
r_comp = core.zoomv.Compensate(clip, r_super, r_vectors{compensate_kwargs})

c_comp.set_output(0)
r_comp.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        compensate_kwargs = compensate_kwargs,
    )
}

/// Generate a comparison script for Flow filter testing.
/// This generates Super + Analyse for both C and Rust, then applies Flow.
pub fn generate_flow_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    flow_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let flow_kwargs = if !flow_params.to_flow_kwargs().is_empty() {
        format!(", {}", flow_params.to_flow_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> Flow
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super{analyse_kwargs})
c_flow = core.mv.Flow(clip, c_super, c_vectors{flow_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> Flow
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super{analyse_kwargs})
r_flow = core.zoomv.Flow(clip, r_super, r_vectors{flow_kwargs})

c_flow.set_output(0)
r_flow.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        flow_kwargs = flow_kwargs,
    )
}

/// Generate a comparison script for FlowBlur filter testing.
/// This generates Super + backward/forward Analyse clips for both C and Rust, then applies FlowBlur.
pub fn generate_flow_blur_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    flow_blur_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let mut analyse_params = analyse_params.clone();
    let delta = analyse_params.delta.unwrap_or(1);
    analyse_params.isb = None;
    analyse_params.delta = None;
    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let flow_blur_kwargs = if !flow_blur_params.to_flow_blur_kwargs().is_empty() {
        format!(", {}", flow_blur_params.to_flow_blur_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> FlowBlur
c_super = core.mv.Super(clip{super_kwargs})
c_mvbw = core.mv.Analyse(c_super{analyse_kwargs}, isb=True, delta={delta})
c_mvfw = core.mv.Analyse(c_super{analyse_kwargs}, isb=False, delta={delta})
c_flow_blur = core.mv.FlowBlur(clip, c_super, c_mvbw, c_mvfw{flow_blur_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> FlowBlur
r_super = core.zoomv.Super(clip{super_kwargs})
r_mvbw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=True, delta={delta})
r_mvfw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=False, delta={delta})
r_flow_blur = core.zoomv.FlowBlur(clip, r_super, r_mvbw, r_mvfw{flow_blur_kwargs})

c_flow_blur.set_output(0)
r_flow_blur.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        flow_blur_kwargs = flow_blur_kwargs,
        delta = delta,
    )
}

/// Generate a comparison script for FlowFPS filter testing.
/// This generates Super + backward/forward Analyse clips for both C and Rust, then applies FlowFPS.
pub fn generate_flow_fps_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    flow_fps_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let mut analyse_params = analyse_params.clone();
    let delta = analyse_params.delta.unwrap_or(1);
    analyse_params.isb = None;
    analyse_params.delta = None;
    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let flow_fps_kwargs = if !flow_fps_params.to_flow_fps_kwargs().is_empty() {
        format!(", {}", flow_fps_params.to_flow_fps_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}
clip = core.std.AssumeFPS(clip, fpsnum=24, fpsden=1)

# Apply C MVTools: Super -> Analyse -> FlowFPS
c_super = core.mv.Super(clip{super_kwargs})
c_mvbw = core.mv.Analyse(c_super{analyse_kwargs}, isb=True, delta={delta})
c_mvfw = core.mv.Analyse(c_super{analyse_kwargs}, isb=False, delta={delta})
c_flow_fps = core.mv.FlowFPS(clip, c_super, c_mvbw, c_mvfw{flow_fps_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> FlowFPS
r_super = core.zoomv.Super(clip{super_kwargs})
r_mvbw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=True, delta={delta})
r_mvfw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=False, delta={delta})
r_flow_fps = core.zoomv.FlowFPS(clip, r_super, r_mvbw, r_mvfw{flow_fps_kwargs})

c_flow_fps.set_output(0)
r_flow_fps.set_output(1)
clip.set_output(2)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        flow_fps_kwargs = flow_fps_kwargs,
        delta = delta,
    )
}

/// Generate a comparison script for BlockFPS filter testing.
/// This generates Super + backward/forward Analyse clips for both C and Rust, then applies BlockFPS.
pub fn generate_block_fps_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    block_fps_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let mut analyse_params = analyse_params.clone();
    let delta = analyse_params.delta.unwrap_or(1);
    analyse_params.isb = None;
    analyse_params.delta = None;
    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let block_fps_kwargs = if !block_fps_params.to_block_fps_kwargs().is_empty() {
        format!(", {}", block_fps_params.to_block_fps_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}
clip = core.std.AssumeFPS(clip, fpsnum=24, fpsden=1)

# Apply C MVTools: Super -> Analyse -> BlockFPS
c_super = core.mv.Super(clip{super_kwargs})
c_mvbw = core.mv.Analyse(c_super{analyse_kwargs}, isb=True, delta={delta})
c_mvfw = core.mv.Analyse(c_super{analyse_kwargs}, isb=False, delta={delta})
c_block_fps = core.mv.BlockFPS(clip, c_super, c_mvbw, c_mvfw{block_fps_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> BlockFPS
r_super = core.zoomv.Super(clip{super_kwargs})
r_mvbw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=True, delta={delta})
r_mvfw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=False, delta={delta})
r_block_fps = core.zoomv.BlockFPS(clip, r_super, r_mvbw, r_mvfw{block_fps_kwargs})

c_block_fps.set_output(0)
r_block_fps.set_output(1)
clip.set_output(2)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        block_fps_kwargs = block_fps_kwargs,
        delta = delta,
    )
}

/// Generate a comparison script for FlowInter filter testing.
/// This generates Super + backward/forward Analyse clips for both C and Rust, then applies FlowInter.
pub fn generate_flow_inter_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    flow_inter_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let mut analyse_params = analyse_params.clone();
    let delta = analyse_params.delta.unwrap_or(1);
    analyse_params.isb = None;
    analyse_params.delta = None;
    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let flow_inter_kwargs = if !flow_inter_params.to_flow_inter_kwargs().is_empty() {
        format!(", {}", flow_inter_params.to_flow_inter_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> FlowInter
c_super = core.mv.Super(clip{super_kwargs})
c_mvbw = core.mv.Analyse(c_super{analyse_kwargs}, isb=True, delta={delta})
c_mvfw = core.mv.Analyse(c_super{analyse_kwargs}, isb=False, delta={delta})
c_flow_inter = core.mv.FlowInter(clip, c_super, c_mvbw, c_mvfw{flow_inter_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> FlowInter
r_super = core.zoomv.Super(clip{super_kwargs})
r_mvbw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=True, delta={delta})
r_mvfw = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=False, delta={delta})
r_flow_inter = core.zoomv.FlowInter(clip, r_super, r_mvbw, r_mvfw{flow_inter_kwargs})

c_flow_inter.set_output(0)
r_flow_inter.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        flow_inter_kwargs = flow_inter_kwargs,
        delta = delta,
    )
}

/// Generate a comparison script for Mask filter testing.
/// This generates Super + Analyse for both C and Rust, then applies Mask.
pub fn generate_mask_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    mask_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let mask_kwargs = if !mask_params.to_mask_kwargs().is_empty() {
        format!(", {}", mask_params.to_mask_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> Mask
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super{analyse_kwargs})
c_mask = core.mv.Mask(clip, c_vectors{mask_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> Mask
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super{analyse_kwargs})
r_mask = core.zoomv.Mask(clip, r_vectors{mask_kwargs})

c_mask.set_output(0)
r_mask.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        mask_kwargs = mask_kwargs,
    )
}

pub fn generate_sc_detection_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    sc_detection_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let sc_detection_kwargs = if !sc_detection_params.to_sc_detection_kwargs().is_empty() {
        format!(", {}", sc_detection_params.to_sc_detection_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> SCDetection
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super{analyse_kwargs})
c_sc_detection = core.mv.SCDetection(clip, c_vectors{sc_detection_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> SCDetection
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super{analyse_kwargs})
r_sc_detection = core.zoomv.SCDetection(clip, r_vectors{sc_detection_kwargs})

c_sc_detection.set_output(0)
r_sc_detection.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        sc_detection_kwargs = sc_detection_kwargs,
    )
}

pub fn generate_depan_analyse_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    depan_analyse_params: &FilterParams,
) -> String {
    let super_kwargs = if !super_params.to_kwargs().is_empty() {
        format!(", {}", super_params.to_kwargs())
    } else {
        String::new()
    };

    let analyse_kwargs = if !analyse_params.to_kwargs().is_empty() {
        format!(", {}", analyse_params.to_kwargs())
    } else {
        String::new()
    };

    let depan_kwargs = if !depan_analyse_params.to_depan_analyse_kwargs().is_empty() {
        format!(", {}", depan_analyse_params.to_depan_analyse_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: Super -> Analyse -> DepanAnalyse
c_super = core.mv.Super(clip{super_kwargs})
c_vectors = core.mv.Analyse(c_super{analyse_kwargs})
c_depan = core.mv.DepanAnalyse(clip, c_vectors{depan_kwargs})

# Apply Rust ZoomVTools: Super -> Analyse -> DepanAnalyse
r_super = core.zoomv.Super(clip{super_kwargs})
r_vectors = core.zoomv.Analyse(r_super{analyse_kwargs})
r_depan = core.zoomv.DepanAnalyse(clip, r_vectors{depan_kwargs})

c_depan.set_output(0)
r_depan.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
        analyse_kwargs = analyse_kwargs,
        depan_kwargs = depan_kwargs,
    )
}

pub fn generate_depan_estimate_comparison_script(
    clip_config: &TestClipConfig,
    depan_estimate_params: &FilterParams,
) -> String {
    let depan_kwargs = if !depan_estimate_params.to_depan_estimate_kwargs().is_empty() {
        format!(", {}", depan_estimate_params.to_depan_estimate_kwargs())
    } else {
        String::new()
    };

    format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Apply C MVTools: DepanEstimate (standalone, no Super/Analyse needed)
c_depan = core.mv.DepanEstimate(clip{depan_kwargs})

# Apply Rust ZoomVTools: DepanEstimate
r_depan = core.zoomv.DepanEstimate(clip{depan_kwargs})

c_depan.set_output(0)
r_depan.set_output(1)
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        depan_kwargs = depan_kwargs,
    )
}

pub fn generate_degrain_comparison_script(
    clip_config: &TestClipConfig,
    super_params: &FilterParams,
    analyse_params: &FilterParams,
    degrain_params: &FilterParams,
    radius: usize,
) -> String {
    assert!(
        (1..=6).contains(&radius),
        "unsupported Degrain radius: {radius}"
    );

    let super_params_str = super_params.to_kwargs();
    let super_kwargs = if !super_params_str.is_empty() {
        format!(", {}", super_params_str)
    } else {
        String::new()
    };

    let mut analyse_params = analyse_params.clone();
    analyse_params.isb = None;
    analyse_params.delta = None;
    let analyse_params_str = analyse_params.to_kwargs();
    let analyse_kwargs = if !analyse_params_str.is_empty() {
        format!(", {}", analyse_params_str)
    } else {
        String::new()
    };

    let degrain_params_str = degrain_params.to_degrain_kwargs();
    let degrain_kwargs = if !degrain_params_str.is_empty() {
        format!(", {}", degrain_params_str)
    } else {
        String::new()
    };

    let mut script = format!(
        r#"
import vapoursynth as vs
core = vs.core

# Generate base clip
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={length})
{content_script}

# Build super clips for both plugins
c_super = core.mv.Super(clip{super_kwargs})
r_super = core.zoomv.Super(clip{super_kwargs})
"#,
        width = clip_config.width,
        height = clip_config.height,
        format = clip_config.format,
        length = clip_config.length,
        content_script = clip_config.content_type.to_script(),
        super_kwargs = super_kwargs,
    );

    let mut c_vectors = Vec::new();
    let mut r_vectors = Vec::new();

    for delta in 1..=radius {
        writeln!(
            &mut script,
            "c_mvbw{delta} = core.mv.Analyse(c_super{analyse_kwargs}, isb=True, delta={delta})",
        )
        .unwrap();
        writeln!(
            &mut script,
            "c_mvfw{delta} = core.mv.Analyse(c_super{analyse_kwargs}, isb=False, delta={delta})",
        )
        .unwrap();
        writeln!(
            &mut script,
            "r_mvbw{delta} = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=True, delta={delta})",
        )
        .unwrap();
        writeln!(
            &mut script,
            "r_mvfw{delta} = core.zoomv.Analyse(r_super{analyse_kwargs}, isb=False, delta={delta})",
        )
        .unwrap();

        c_vectors.push(format!("c_mvbw{delta}"));
        c_vectors.push(format!("c_mvfw{delta}"));
        r_vectors.push(format!("r_mvbw{delta}"));
        r_vectors.push(format!("r_mvfw{delta}"));
    }

    writeln!(
        &mut script,
        "c_degrain = core.mv.Degrain{radius}(clip, c_super, {}{degrain_kwargs})",
        c_vectors.join(", "),
    )
    .unwrap();
    writeln!(
        &mut script,
        "r_degrain = core.zoomv.Degrain{radius}(clip, r_super, {}{degrain_kwargs})",
        r_vectors.join(", "),
    )
    .unwrap();

    script.push_str("\nc_degrain.set_output(0)\nr_degrain.set_output(1)\n");
    script
}
