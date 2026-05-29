#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

use anyhow::{Result, anyhow, bail, ensure};
use vapoursynth::{
    format::{ColorFamily, SampleType},
    node::Node,
    prelude::Property,
    video_info::{Resolution, VideoInfo},
};

use crate::{
    filters::MVAnalysisData,
    params::{MVPlaneSet, Subpel},
};
use zoomvtools::filters::analyse::SuperClipInfo;

pub(crate) struct SuperClipProps {
    pub(crate) height: NonZeroUsize,
    pub(crate) hpad: usize,
    pub(crate) vpad: usize,
    pub(crate) pel: Subpel,
    pub(crate) mode_yuv: MVPlaneSet,
    pub(crate) levels: usize,
}

impl SuperClipProps {
    pub(crate) const fn geometry_only(height: NonZeroUsize, hpad: usize, pel: Subpel) -> Self {
        Self {
            height,
            hpad,
            vpad: 0,
            pel,
            mode_yuv: MVPlaneSet::empty(),
            levels: 0,
        }
    }
}

impl From<SuperClipProps> for SuperClipInfo {
    fn from(value: SuperClipProps) -> Self {
        Self {
            height: value.height,
            hpad: value.hpad,
            vpad: value.vpad,
            pel: value.pel,
            mode_yuv: value.mode_yuv,
            levels: value.levels,
        }
    }
}

pub(crate) fn read_super_clip_basic_props<'core>(
    super_clip: &Node<'core>,
    filter_name: &str,
) -> Result<(NonZeroUsize, usize, Subpel)> {
    let first_frame = super_clip.get_frame(0).map_err(|err| {
        anyhow!(
            "{filter_name}: failed to retrieve first frame from super clip. Error message: {err}"
        )
    })?;

    let props = first_frame.props();
    let missing = format!(
        "{filter_name}: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
    let invalid = format!("{filter_name}: parameters from super clip appear to be wrong.");

    let height = NonZeroUsize::new(
        usize::try_from(
            props
                .get_int("Super_height")
                .map_err(|_| anyhow!(missing.clone()))?,
        )
        .map_err(|_| anyhow!(invalid.clone()))?,
    )
    .ok_or_else(|| anyhow!(invalid.clone()))?;
    let hpad = usize::try_from(
        props
            .get_int("Super_hpad")
            .map_err(|_| anyhow!(missing.clone()))?,
    )
    .map_err(|_| anyhow!(invalid.clone()))?;
    let pel = Subpel::try_from(props.get_int("Super_pel").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;

    Ok((height, hpad, pel))
}

pub(crate) fn read_super_clip_props<'core>(
    super_clip: &Node<'core>,
    filter_name: &str,
) -> Result<SuperClipProps> {
    let first_frame = super_clip.get_frame(0).map_err(|err| {
        anyhow!(
            "{filter_name}: failed to retrieve first frame from super clip. Error message: {err}"
        )
    })?;

    let props = first_frame.props();
    let missing = format!(
        "{filter_name}: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
    let invalid = format!("{filter_name}: parameters from super clip appear to be wrong.");

    let height = NonZeroUsize::new(
        usize::try_from(
            props
                .get_int("Super_height")
                .map_err(|_| anyhow!(missing.clone()))?,
        )
        .map_err(|_| anyhow!(invalid.clone()))?,
    )
    .ok_or_else(|| anyhow!(invalid.clone()))?;
    let hpad = usize::try_from(
        props
            .get_int("Super_hpad")
            .map_err(|_| anyhow!(missing.clone()))?,
    )
    .map_err(|_| anyhow!(invalid.clone()))?;
    let vpad = usize::try_from(
        props
            .get_int("Super_vpad")
            .map_err(|_| anyhow!(missing.clone()))?,
    )
    .map_err(|_| anyhow!(invalid.clone()))?;
    let pel = Subpel::try_from(
        props
            .get_int("Super_pel")
            .map_err(|_| anyhow!(missing.clone()))?,
    )
    .map_err(|_| anyhow!(invalid.clone()))?;
    let mode_yuv = MVPlaneSet::from_bits(
        u8::try_from(
            props
                .get_int("Super_modeyuv")
                .map_err(|_| anyhow!(missing.clone()))?,
        )
        .map_err(|_| anyhow!(invalid.clone()))?,
    )
    .ok_or_else(|| anyhow!(invalid.clone()))?;
    let levels = usize::try_from(
        props
            .get_int("Super_levels")
            .map_err(|_| anyhow!(missing))?,
    )
    .map_err(|_| anyhow!(invalid))?;

    Ok(SuperClipProps {
        height,
        hpad,
        vpad,
        pel,
        mode_yuv,
        levels,
    })
}

pub(crate) fn standard_input_format_error(filter_name: &str) -> String {
    format!(
        "{filter_name}: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
    )
}

pub(crate) fn validate_standard_input<'core>(
    info: VideoInfo<'core>,
    filter_name: &str,
) -> Result<Resolution> {
    let resolution = match info.resolution {
        Property::Constant(resolution) => resolution,
        Property::Variable => bail!(standard_input_format_error(filter_name)),
    };

    let format = info.format;
    ensure!(
        format.bits_per_sample() <= 16
            && format.sample_type() == SampleType::Integer
            && [ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            && format.sub_sampling_w() <= 1
            && format.sub_sampling_h() <= 1,
        "{}",
        standard_input_format_error(filter_name)
    );

    Ok(resolution)
}

pub(crate) fn constant_super_resolution<'core>(
    super_clip: &Node<'core>,
    filter_name: &str,
) -> Result<Resolution> {
    match super_clip.info().resolution {
        Property::Constant(resolution) => Ok(resolution),
        Property::Variable => bail!("{filter_name}: super clip from mv.Super must be constant."),
    }
}

pub(crate) fn validate_non_negative_scene_thresholds(
    thscd1: Option<i64>,
    thscd2: Option<i64>,
    filter_name: &str,
) -> Result<()> {
    ensure!(
        thscd1.is_none_or(|value| value >= 0),
        "{filter_name}: thscd1 must be non-negative."
    );
    ensure!(
        thscd2.is_none_or(|value| value >= 0),
        "{filter_name}: thscd2 must be non-negative."
    );

    Ok(())
}

pub(crate) fn validate_vector_pair(
    mvbw_data: &MVAnalysisData,
    mvfw_data: &MVAnalysisData,
    thscd1: &mut u64,
    thscd2: &mut u64,
    filter_name: &str,
) -> Result<()> {
    mvbw_data.scale_thscd(thscd1, thscd2, filter_name)?;
    validate_vector_pair_direction_and_delta(mvbw_data, mvfw_data, filter_name)
}

pub(crate) fn validate_vector_pair_direction_and_delta(
    mvbw_data: &MVAnalysisData,
    mvfw_data: &MVAnalysisData,
    filter_name: &str,
) -> Result<()> {
    mvbw_data.check_similarity(mvfw_data, filter_name, "mvbw", "mvfw")?;

    ensure!(
        mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
        "{filter_name}: cannot use motion vectors with absolute frame references."
    );
    ensure!(
        mvbw_data.delta_frame == mvfw_data.delta_frame,
        "{filter_name}: mvbw and mvfw must be generated with the same delta."
    );
    ensure!(
        mvbw_data.is_backward,
        "{filter_name}: mvbw must be generated with isb=True."
    );
    ensure!(
        !mvfw_data.is_backward,
        "{filter_name}: mvfw must be generated with isb=False."
    );

    Ok(())
}

#[allow(
    dead_code,
    reason = "kept for wrapper validation paths that are still migrating to shared helpers"
)]
pub(crate) fn validate_vector_pair_direction_and_ref_type(
    mvbw_data: &MVAnalysisData,
    mvfw_data: &MVAnalysisData,
    filter_name: &str,
) -> Result<()> {
    mvbw_data.check_similarity(mvfw_data, filter_name, "mvbw", "mvfw")?;

    ensure!(
        mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
        "{filter_name}: cannot use motion vectors with absolute frame references."
    );
    ensure!(
        mvbw_data.is_backward,
        "{filter_name}: mvbw must be generated with isb=True."
    );
    ensure!(
        !mvfw_data.is_backward,
        "{filter_name}: mvfw must be generated with isb=False."
    );

    Ok(())
}

pub(crate) fn validate_vector_super_geometry(
    vectors_data: &MVAnalysisData,
    super_props: &SuperClipProps,
    super_width: usize,
    source_size: Option<(usize, usize)>,
    filter_name: &str,
) -> Result<()> {
    let error_message = format!("{filter_name}: wrong source or super clip frame size.");
    validate_vector_super_geometry_with_message(
        vectors_data,
        super_props,
        super_width,
        source_size,
        &error_message,
    )
}

pub(crate) fn validate_vector_super_geometry_with_message(
    vectors_data: &MVAnalysisData,
    super_props: &SuperClipProps,
    super_width: usize,
    source_size: Option<(usize, usize)>,
    error_message: &str,
) -> Result<()> {
    let vectors_super_width = super_props
        .hpad
        .checked_mul(2)
        .and_then(|padding| super_width.checked_sub(padding))
        .ok_or_else(|| anyhow!(error_message.to_owned()))?;

    ensure!(
        vectors_data.height == super_props.height
            && vectors_data.width.get() == vectors_super_width
            && vectors_data.pel == super_props.pel,
        "{}",
        error_message
    );

    if let Some((source_width, source_height)) = source_size {
        ensure!(
            vectors_data.width.get() == source_width && vectors_data.height.get() == source_height,
            "{}",
            error_message
        );
    }

    Ok(())
}
