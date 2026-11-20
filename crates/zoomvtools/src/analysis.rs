#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};
use std::num::{NonZeroU8, NonZeroUsize};

use crate::params::{MotionFlags, Subpel};

/// Frame property key for serialized [`MVAnalysisData`] metadata.
pub const PROP_MVANALYSISDATA: &str = "MVTools_MVAnalysisData";
/// Frame property key for packed motion-vector block data.
pub const PROP_VECTORS: &str = "MVTools_vectors";

/// Serialized analysis metadata that describes a motion-vector clip's geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MVAnalysisData {
    /// Motion-analysis block width in pixels.
    pub blk_size_x: NonZeroUsize,
    /// Motion-analysis block height in pixels.
    pub blk_size_y: NonZeroUsize,
    /// Subpixel precision used at the finest analysis level.
    pub pel: Subpel,
    /// Number of pyramid levels stored in the vector stream.
    pub level_count: usize,
    /// Signed frame offset between source and reference frames.
    pub delta_frame: isize,
    /// Whether vectors point to a past frame instead of a future frame.
    pub is_backward: bool,
    /// Motion-analysis feature flags that affect compatibility and threshold scaling.
    pub motion_flags: MotionFlags,
    /// Frame width in pixels.
    pub width: NonZeroUsize,
    /// Frame height in pixels.
    pub height: NonZeroUsize,
    /// Horizontal overlap between neighboring blocks in pixels.
    pub overlap_x: usize,
    /// Vertical overlap between neighboring blocks in pixels.
    pub overlap_y: usize,
    /// Number of blocks across the finest analysis plane.
    pub blk_x: NonZeroUsize,
    /// Number of blocks down the finest analysis plane.
    pub blk_y: NonZeroUsize,
    /// Bit depth shared by the referenced clip planes.
    pub bits_per_sample: NonZeroU8,
    /// Vertical chroma subsampling ratio relative to luma.
    pub y_ratio_uv: NonZeroU8,
    /// Horizontal chroma subsampling ratio relative to luma.
    pub x_ratio_uv: NonZeroU8,
    /// Horizontal frame padding required by the analysis pipeline.
    pub h_padding: usize,
    /// Vertical frame padding required by the analysis pipeline.
    pub v_padding: usize,
}

impl MVAnalysisData {
    /// Converts an 8-bit 8x8 SAD threshold and percentage to native vector-grid thresholds.
    ///
    /// # Errors
    /// Rejects non-finite or out-of-range percentages, invalid bit depths and overflowing values.
    pub fn scale_thscd_percent(
        &self,
        thscd1: u64,
        percent: f64,
        filter_name: &str,
    ) -> Result<(u64, u64)> {
        ensure!(
            thscd1 <= 8 * 8 * 255,
            "{filter_name}: thscd1 can be at most 16320"
        );
        ensure!(
            (0.0..=100.0).contains(&percent),
            "{filter_name}: scene percentage must be between 0 and 100"
        );
        let sad = self.scale_native_sad(thscd1, filter_name)?;
        let blocks = self
            .blk_x
            .get()
            .checked_mul(self.blk_y.get())
            .ok_or_else(|| anyhow::anyhow!("{filter_name}: block count overflow"))?;
        Ok((sad, (percent * blocks as f64 / 100.0).floor() as u64))
    }

    pub(crate) fn scale_native_sad(&self, sad: u64, filter_name: &str) -> Result<u64> {
        ensure!(
            self.bits_per_sample.get() <= 16,
            "{filter_name}: invalid bit depth"
        );
        let area = self
            .blk_size_x
            .get()
            .checked_mul(self.blk_size_y.get())
            .ok_or_else(|| anyhow::anyhow!("{filter_name}: block area overflow"))?;
        let chroma = if self.motion_flags.contains(MotionFlags::USE_CHROMA_MOTION) {
            1.0 + 2.0 / (f64::from(self.x_ratio_uv.get()) * f64::from(self.y_ratio_uv.get()))
        } else {
            1.0
        };
        let peak = (1u64 << self.bits_per_sample.get()) - 1;
        let scaled = sad as f64 * area as f64 / 64.0 * chroma * peak as f64 / 255.0;
        ensure!(
            scaled < i64::MAX as f64,
            "{filter_name}: SAD threshold overflow"
        );
        Ok(scaled.round() as u64)
    }
    /// Serializes this metadata into the stable property-byte layout.
    #[must_use]
    #[inline]
    pub fn bytes(&self) -> Vec<u8> {
        let prop_data = MVAnalysisPropData::from(*self);
        // SAFETY: `MVAnalysisPropData` is `repr(C)` and copied as raw bytes.
        unsafe {
            std::slice::from_raw_parts(
                (&prop_data as *const MVAnalysisPropData).cast::<u8>(),
                size_of::<MVAnalysisPropData>(),
            )
            .to_vec()
        }
    }

    /// Decodes metadata from a [`PROP_MVANALYSISDATA`] property payload.
    ///
    /// Returns an error if the byte length or any encoded field is invalid.
    #[inline]
    pub fn from_bytes(data: &[u8], filter_name: &str, vector_name: &str) -> Result<Self> {
        if data.len() != size_of::<MVAnalysisPropData>() {
            bail!(
                "{filter_name}: Property {PROP_MVANALYSISDATA} in first frame of {vector_name} has wrong size"
            );
        }

        // SAFETY: Size has been verified above and the representation is `repr(C)`.
        let data = unsafe { std::ptr::read_unaligned(data.as_ptr().cast::<MVAnalysisPropData>()) };
        Self::try_from(data)
    }

    /// Scales scene-change thresholds to this stream's block size and bit depth.
    #[inline]
    pub fn scale_thscd(&self, thscd1: &mut u64, thscd2: &mut u64, filter_name: &str) -> Result<()> {
        const MAX_SAD: u64 = 8 * 8 * 255;

        if *thscd1 > MAX_SAD {
            bail!("{filter_name}: thscd1 can be at most {MAX_SAD}");
        }
        ensure!(
            self.bits_per_sample.get() <= 16,
            "{filter_name}: invalid bit depth"
        );

        const REFERENCE_BLOCK_SIZE: u64 = 8 * 8;
        let area = self
            .blk_size_x
            .get()
            .checked_mul(self.blk_size_y.get())
            .ok_or_else(|| anyhow::anyhow!("{filter_name}: block area overflow"))?;
        let mut sad = thscd1
            .checked_mul(area as u64)
            .ok_or_else(|| anyhow::anyhow!("{filter_name}: SAD threshold overflow"))?
            / REFERENCE_BLOCK_SIZE;
        if self.motion_flags.contains(MotionFlags::USE_CHROMA_MOTION) {
            let ratio = u64::from(self.x_ratio_uv.get()) * u64::from(self.y_ratio_uv.get());
            sad = (sad / ratio)
                .checked_mul(2)
                .and_then(|chroma| sad.checked_add(chroma))
                .ok_or_else(|| anyhow::anyhow!("{filter_name}: SAD threshold overflow"))?;
        }

        let pixel_max = (1u64 << self.bits_per_sample.get()) - 1;
        let scaled = (sad as f64) * pixel_max as f64 / 255.0 + 0.5;
        ensure!(
            scaled < i64::MAX as f64,
            "{filter_name}: SAD threshold overflow"
        );
        let count = thscd2
            .checked_mul(self.blk_x.get() as u64)
            .and_then(|v| v.checked_mul(self.blk_y.get() as u64))
            .ok_or_else(|| anyhow::anyhow!("{filter_name}: scene threshold overflow"))?
            / 256;
        *thscd1 = scaled as u64;
        *thscd2 = count;

        Ok(())
    }

    /// Validates that another vector stream matches this stream's required layout.
    #[inline]
    pub fn check_similarity(
        &self,
        other: &MVAnalysisData,
        filter_name: &str,
        name1: &str,
        name2: &str,
    ) -> Result<()> {
        ensure!(
            self.width == other.width,
            "{filter_name}: {name1} and {name2} have different widths.",
        );
        ensure!(
            self.height == other.height,
            "{filter_name}: {name1} and {name2} have different heights."
        );
        ensure!(
            self.blk_size_x == other.blk_size_x && self.blk_size_y == other.blk_size_y,
            "{filter_name}: {name1} and {name2} have different block sizes."
        );
        ensure!(
            self.pel == other.pel,
            "{filter_name}: {name1} and {name2} have different pel precision."
        );
        ensure!(
            self.overlap_x == other.overlap_x && self.overlap_y == other.overlap_y,
            "{filter_name}: {name1} and {name2} have different overlap."
        );
        ensure!(
            self.x_ratio_uv == other.x_ratio_uv,
            "{filter_name}: {name1} and {name2} have different horizontal subsampling."
        );
        ensure!(
            self.y_ratio_uv == other.y_ratio_uv,
            "{filter_name}: {name1} and {name2} have different vertical subsampling."
        );
        ensure!(
            self.bits_per_sample == other.bits_per_sample,
            "{filter_name}: {name1} and {name2} have different bit depth."
        );
        ensure!(
            self.h_padding == other.h_padding && self.v_padding == other.v_padding,
            "{filter_name}: {name1} and {name2} have different padding."
        );

        Ok(())
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct MVAnalysisPropData {
    magic_key: u32,
    version: u32,
    blk_size_x: u32,
    blk_size_y: u32,
    pel: u32,
    level_count: u32,
    delta_frame: i32,
    is_backward: u32,
    cpu_flags: u32,
    motion_flags: u32,
    width: u32,
    height: u32,
    overlap_x: u32,
    overlap_y: u32,
    blk_x: u32,
    blk_y: u32,
    bits_per_sample: u32,
    y_ratio_uv: u32,
    x_ratio_uv: u32,
    h_padding: u32,
    v_padding: u32,
}

#[allow(clippy::non_zero_suggestions)]
impl From<MVAnalysisData> for MVAnalysisPropData {
    fn from(value: MVAnalysisData) -> Self {
        Self {
            magic_key: 0,
            version: 0,
            blk_size_x: u32::try_from(value.blk_size_x.get()).expect("blk_size_x fits u32"),
            blk_size_y: u32::try_from(value.blk_size_y.get()).expect("blk_size_y fits u32"),
            pel: u32::from(u8::from(value.pel)),
            level_count: u32::try_from(value.level_count).expect("level_count fits u32"),
            delta_frame: i32::try_from(value.delta_frame).expect("delta_frame fits i32"),
            is_backward: u32::from(value.is_backward),
            cpu_flags: 0,
            motion_flags: u32::from(value.motion_flags.bits()),
            width: u32::try_from(value.width.get()).expect("width fits u32"),
            height: u32::try_from(value.height.get()).expect("height fits u32"),
            overlap_x: u32::try_from(value.overlap_x).expect("overlap_x fits u32"),
            overlap_y: u32::try_from(value.overlap_y).expect("overlap_y fits u32"),
            blk_x: u32::try_from(value.blk_x.get()).expect("blk_x fits u32"),
            blk_y: u32::try_from(value.blk_y.get()).expect("blk_y fits u32"),
            bits_per_sample: u32::from(value.bits_per_sample.get()),
            y_ratio_uv: u32::from(value.y_ratio_uv.get()),
            x_ratio_uv: u32::from(value.x_ratio_uv.get()),
            h_padding: u32::try_from(value.h_padding).expect("h_padding fits u32"),
            v_padding: u32::try_from(value.v_padding).expect("v_padding fits u32"),
        }
    }
}

impl TryFrom<MVAnalysisPropData> for MVAnalysisData {
    type Error = anyhow::Error;

    #[inline]
    fn try_from(value: MVAnalysisPropData) -> Result<Self> {
        Ok(Self {
            blk_size_x: NonZeroUsize::new(usize::try_from(value.blk_size_x)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero blk_size_x"))?,
            blk_size_y: NonZeroUsize::new(usize::try_from(value.blk_size_y)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero blk_size_y"))?,
            pel: Subpel::try_from(i64::from(value.pel))?,
            level_count: usize::try_from(value.level_count)?,
            delta_frame: isize::try_from(value.delta_frame)?,
            is_backward: value.is_backward != 0,
            motion_flags: MotionFlags::from_bits(u8::try_from(value.motion_flags)?)
                .ok_or_else(|| anyhow::anyhow!("invalid motion flags"))?,
            width: NonZeroUsize::new(usize::try_from(value.width)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero width"))?,
            height: NonZeroUsize::new(usize::try_from(value.height)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero height"))?,
            overlap_x: usize::try_from(value.overlap_x)?,
            overlap_y: usize::try_from(value.overlap_y)?,
            blk_x: NonZeroUsize::new(usize::try_from(value.blk_x)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero blk_x"))?,
            blk_y: NonZeroUsize::new(usize::try_from(value.blk_y)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero blk_y"))?,
            bits_per_sample: NonZeroU8::new(u8::try_from(value.bits_per_sample)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero bits_per_sample"))?,
            y_ratio_uv: NonZeroU8::new(u8::try_from(value.y_ratio_uv)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero y_ratio_uv"))?,
            x_ratio_uv: NonZeroU8::new(u8::try_from(value.x_ratio_uv)?)
                .ok_or_else(|| anyhow::anyhow!("invalid zero x_ratio_uv"))?,
            h_padding: usize::try_from(value.h_padding)?,
            v_padding: usize::try_from(value.v_padding)?,
        })
    }
}
