#[cfg(test)]
mod tests;

use std::{
    cmp::{max, min},
    mem::size_of,
    num::NonZeroUsize,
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
    PLUGIN_IDENTIFIER,
    fake::group_of_planes::FakeGroupOfPlanes,
    filters::{MVAnalysisData, mv_analyse::PROP_VECTORS},
    params::{MV_DEFAULT_SCD1, MV_DEFAULT_SCD2, Subpel},
    resize::SimpleResize,
    util::{
        Pixel, get_dbg, get_dbg_mut, plane_with_padding, plane_with_padding_mut, reduce_fraction,
    },
};

pub struct FlowFPS<'core> {
    node: Node<'core>,
    info: VideoInfo<'core>,
    source_num_frames: usize,
    finest: Node<'core>,
    mvbw: Node<'core>,
    mvfw: Node<'core>,
    mvbw_data: MVAnalysisData,
    mvfw_data: MVAnalysisData,
    maskmode: u8,
    ml: f64,
    blend: bool,
    thscd1: u64,
    thscd2: u64,
    blk_x_padded: NonZeroUsize,
    blk_y_padded: NonZeroUsize,
    height_padded: NonZeroUsize,
    height_padded_uv: NonZeroUsize,
    width_uv: NonZeroUsize,
    height_uv: NonZeroUsize,
    h_padding_uv: usize,
    v_padding_uv: usize,
    v_pitch_y: NonZeroUsize,
    v_pitch_uv: NonZeroUsize,
    upsizer: SimpleResize,
    upsizer_uv: Option<SimpleResize>,
    fa: u64,
    fb: u64,
}

fn read_flow_fps_super_props<'core>(
    super_clip: &Node<'core>,
) -> Result<(NonZeroUsize, usize, Subpel)> {
    let evil = super_clip.get_frame(0).map_err(|err| {
        anyhow!("FlowFPS: failed to retrieve first frame from super clip. Error message: {err}")
    })?;

    let props = evil.props();
    let missing = "FlowFPS: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?";
    let invalid = "FlowFPS: parameters from super clip appear to be wrong.";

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

    let super_pel = Subpel::try_from(props.get_int("Super_pel").map_err(|_| anyhow!(missing))?)
        .map_err(|_| anyhow!(invalid))?;

    Ok((super_height, super_hpad, super_pel))
}

fn resolve_target_fps(source: Framerate, num: i64, den: i64) -> Result<(u64, u64)> {
    if num == 0 || den == 0 {
        return Ok((source.numerator * 2, source.denominator));
    }

    let num = u64::try_from(num).map_err(|_| anyhow!("FlowFPS: num must be greater than 0."))?;
    let den = u64::try_from(den).map_err(|_| anyhow!("FlowFPS: den must be greater than 0."))?;

    ensure!(num > 0, "FlowFPS: num must be greater than 0.");
    ensure!(den > 0, "FlowFPS: den must be greater than 0.");

    Ok(reduce_fraction(num, den))
}

fn output_num_frames(input_frames: usize, fa: u64, fb: u64) -> usize {
    1 + (input_frames - 1) * usize::try_from(fb).expect("fps ratio fits usize")
        / usize::try_from(fa).expect("fps ratio fits usize")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FrameWindow {
    nleft: usize,
    nright: usize,
    time256: i32,
}

fn frame_window(n: usize, fa: u64, fb: u64, off: usize) -> FrameWindow {
    let nleft = (u128::from(n as u64) * u128::from(fa) / u128::from(fb)) as usize;
    let scaled = (n as f64) * fa as f64 / fb as f64;
    let mut time256 = (scaled - nleft as f64).mul_add(256.0, 0.5) as i32;
    if off > 1 {
        time256 /= off as i32;
    }

    FrameWindow {
        nleft,
        nright: nleft + off,
        time256,
    }
}

fn make_vector_small_masks(
    fake_gop: &FakeGroupOfPlanes,
    blk_x: usize,
    blk_y: usize,
    blk_x_padded: usize,
    blk_y_padded: usize,
) -> (Vec<i16>, Vec<i16>) {
    let mut vx = vec![0; blk_x_padded * blk_y_padded];
    let mut vy = vec![0; blk_x_padded * blk_y_padded];

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            *get_dbg_mut(&mut vx, bx + by * blk_x_padded) = block.vector.x as i16;
            *get_dbg_mut(&mut vy, bx + by * blk_x_padded) = block.vector.y as i16;
        }
    }

    (vx, vy)
}

fn check_and_pad_small_vectors(
    vx_small: &mut [i16],
    vy_small: &mut [i16],
    blk_x_padded: usize,
    blk_y_padded: usize,
    blk_x: usize,
    blk_y: usize,
) {
    if blk_x_padded > blk_x {
        for row in 0..blk_y {
            let vx_right = (*get_dbg(vx_small, row * blk_x_padded + blk_x - 1)).min(0);
            let vy_right = *get_dbg(vy_small, row * blk_x_padded + blk_x - 1);
            for col in blk_x..blk_x_padded {
                *get_dbg_mut(vx_small, row * blk_x_padded + col) = vx_right;
                *get_dbg_mut(vy_small, row * blk_x_padded + col) = vy_right;
            }
        }
    }

    if blk_y_padded > blk_y {
        for col in 0..blk_x_padded {
            let vx_bottom = *get_dbg(vx_small, blk_x_padded * (blk_y - 1) + col);
            let vy_bottom = (*get_dbg(vy_small, blk_x_padded * (blk_y - 1) + col)).min(0);
            for row in blk_y..blk_y_padded {
                *get_dbg_mut(vx_small, blk_x_padded * row + col) = vx_bottom;
                *get_dbg_mut(vy_small, blk_x_padded * row + col) = vy_bottom;
            }
        }
    }
}

fn vector_small_mask_y_to_uv(v_small_y: &[i16], ratio_uv: usize) -> Vec<i16> {
    v_small_y
        .iter()
        .map(|value| if ratio_uv == 2 { *value >> 1 } else { *value })
        .collect()
}

fn check_and_pad_mask_small(
    mask_small: &mut [u8],
    blk_x_padded: usize,
    blk_y_padded: usize,
    blk_x: usize,
    blk_y: usize,
) {
    if blk_x_padded > blk_x {
        for row in 0..blk_y {
            let right = *get_dbg(mask_small, row * blk_x_padded + blk_x - 1);
            for col in blk_x..blk_x_padded {
                *get_dbg_mut(mask_small, row * blk_x_padded + col) = right;
            }
        }
    }

    if blk_y_padded > blk_y {
        for col in 0..blk_x_padded {
            let bottom = *get_dbg(mask_small, blk_x_padded * (blk_y - 1) + col);
            for row in blk_y..blk_y_padded {
                *get_dbg_mut(mask_small, blk_x_padded * row + col) = bottom;
            }
        }
    }
}

fn byte_occ_mask(mask_ptr: &mut u8, occlusion: i32, occ_norm: f64, gamma: f64) {
    if gamma == 1.0 {
        *mask_ptr = max(
            *mask_ptr,
            ((255.0 * occlusion as f64 * occ_norm) as i32).clamp(0, 255) as u8,
        );
    } else {
        *mask_ptr = max(
            *mask_ptr,
            ((255.0 * (occlusion as f64 * occ_norm).powf(gamma)) as i32).clamp(0, 255) as u8,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirror C MakeVectorOcclusionMaskTime inputs"
)]
fn make_vector_occlusion_mask_time(
    fake_gop: &FakeGroupOfPlanes,
    is_backward: bool,
    blk_x: usize,
    blk_y: usize,
    mask_norm_divider: f64,
    gamma: f64,
    pel: Subpel,
    mask_pitch: usize,
    time256: i32,
    blk_step_x: usize,
    blk_step_y: usize,
) -> Vec<u8> {
    let mut mask = vec![0; blk_y * mask_pitch];

    let pel = pel as i32;
    let time4096_x = time256 * 16 / (blk_step_x as i32 * pel);
    let time4096_y = time256 * 16 / (blk_step_y as i32 * pel);
    let occ_norm_x = 80.0 / (mask_norm_divider * blk_step_x as f64 * pel as f64);
    let occ_norm_y = 80.0 / (mask_norm_divider * blk_step_y as f64 * pel as f64);

    for by in 0..blk_y {
        for bx in 0..blk_x {
            let block = fake_gop.get_block(0, bx + by * blk_x);
            let vx = block.vector.x;
            let vy = block.vector.y;

            if bx + 1 < blk_x {
                let right = fake_gop.get_block(0, bx + 1 + by * blk_x);
                if right.vector.x < vx {
                    let occlusion = vx - right.vector.x;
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
                            blk_x as i32 - 1,
                        ) as usize
                    };
                    for bxi in min_b..=max_b {
                        byte_occ_mask(
                            get_dbg_mut(&mut mask, bxi + by * mask_pitch),
                            occlusion,
                            occ_norm_x,
                            gamma,
                        );
                    }
                }
            }

            if by + 1 < blk_y {
                let bottom = fake_gop.get_block(0, bx + (by + 1) * blk_x);
                if bottom.vector.y < vy {
                    let occlusion = vy - bottom.vector.y;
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
                            blk_y as i32 - 1,
                        ) as usize
                    };
                    for byi in min_b..=max_b {
                        byte_occ_mask(
                            get_dbg_mut(&mut mask, bx + byi * mask_pitch),
                            occlusion,
                            occ_norm_y,
                            gamma,
                        );
                    }
                }
            }
        }
    }

    mask
}

fn sample_plane<T: Pixel>(
    plane: &[T],
    stride: usize,
    origin_offset: isize,
    x: usize,
    y: usize,
    vx: i32,
    vy: i32,
    pel: Subpel,
) -> i32 {
    let pel_log = pel.log();
    let index = origin_offset
        + (((y * stride) << pel_log) as isize)
        + ((x << pel_log) as isize)
        + vy as isize * stride as isize
        + vx as isize;
    let index = usize::try_from(index).expect("flow fps sample index must stay in padded plane");
    <T as num_traits::AsPrimitive<i32>>::as_(*get_dbg(plane, index))
}

fn blend_plane<T: Pixel>(
    dst: &mut [T],
    src: &[T],
    reference: &[T],
    dst_stride: usize,
    src_stride: usize,
    ref_stride: usize,
    width: usize,
    height: usize,
    time256: i32,
) {
    for y in 0..height {
        for x in 0..width {
            let value =
                (<T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(src, y * src_stride + x))
                    * (256 - time256) as u32
                    + <T as num_traits::AsPrimitive<u32>>::as_(*get_dbg(
                        reference,
                        y * ref_stride + x,
                    )) * time256 as u32)
                    >> 8;
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInterSimple kernels.
#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
fn flow_inter_simple<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;
            let value = if time256 == 128 {
                let dst_f = sample_plane(
                    forward,
                    forward_stride,
                    forward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_f, vector_index) as i32) >> 1,
                    (*get_dbg(vy_full_f, vector_index) as i32) >> 1,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_b, vector_index) as i32) >> 1,
                    (*get_dbg(vy_full_b, vector_index) as i32) >> 1,
                    pel,
                );
                ((((dst_f + dst_b) << 8)
                    + (dst_b - dst_f)
                        * (*get_dbg(mask_f, vector_index) as i32
                            - *get_dbg(mask_b, vector_index) as i32))
                    >> 9) as u32
            } else {
                let dst_f = sample_plane(
                    forward,
                    forward_stride,
                    forward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8,
                    (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8,
                    pel,
                );
                let dst_b = sample_plane(
                    backward,
                    backward_stride,
                    backward_origin_offset,
                    x,
                    y,
                    (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                    pel,
                );
                ((((dst_f * (255 - *get_dbg(mask_f, vector_index) as i32)
                    + dst_b * *get_dbg(mask_f, vector_index) as i32
                    + 255)
                    >> 8)
                    * (256 - time256)
                    + ((dst_b * (255 - *get_dbg(mask_b, vector_index) as i32)
                        + dst_f * *get_dbg(mask_b, vector_index) as i32
                        + 255)
                        >> 8)
                        * time256)
                    >> 8) as u32
            };
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInter kernels.
#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
fn flow_inter<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;
            let vx_f = (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8;
            let vy_f = (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8;
            let dst_f = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                vx_f,
                vy_f,
                pel,
            );
            let dst_f0 = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            );

            let vx_b = (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let vy_b = (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8;
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                vx_b,
                vy_b,
                pel,
            );
            let dst_b0 = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                0,
                0,
                pel,
            );

            let mask_f = *get_dbg(mask_f, vector_index) as i32;
            let mask_b = *get_dbg(mask_b, vector_index) as i32;
            let mixed_f = (dst_f * (255 - mask_f)
                + ((mask_f * (dst_b * (255 - mask_b) + mask_b * dst_f0) + 255) >> 8)
                + 255)
                >> 8;
            let mixed_b = (dst_b * (255 - mask_b)
                + ((mask_b * (dst_f * (255 - mask_f) + mask_f * dst_b0) + 255) >> 8)
                + 255)
                >> 8;
            let value = ((mixed_f * (256 - time256) + mixed_b * time256) >> 8) as u32;
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value);
        }
    }
}

// TODO: C `MaskFun_AVX2.cpp` has AVX2 FlowInterExtra kernels.
#[expect(
    clippy::too_many_arguments,
    reason = "kernel signature follows C implementation"
)]
fn flow_inter_extra<T: Pixel>(
    dst: &mut [T],
    dst_stride: usize,
    backward: &[T],
    backward_stride: usize,
    backward_origin_offset: isize,
    forward: &[T],
    forward_stride: usize,
    forward_origin_offset: isize,
    vx_full_b: &[i16],
    vx_full_f: &[i16],
    vy_full_b: &[i16],
    vy_full_f: &[i16],
    mask_b: &[u8],
    mask_f: &[u8],
    vector_pitch: usize,
    width: usize,
    height: usize,
    time256: i32,
    pel: Subpel,
    vx_full_bb: &[i16],
    vx_full_ff: &[i16],
    vy_full_bb: &[i16],
    vy_full_ff: &[i16],
) {
    for y in 0..height {
        for x in 0..width {
            let vector_index = y * vector_pitch + x;

            let dst_f = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_f, vector_index) as i32 * time256) >> 8,
                (*get_dbg(vy_full_f, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_ff = sample_plane(
                forward,
                forward_stride,
                forward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_ff, vector_index) as i32 * time256) >> 8,
                (*get_dbg(vy_full_ff, vector_index) as i32 * time256) >> 8,
                pel,
            );
            let dst_b = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                (*get_dbg(vy_full_b, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );
            let dst_bb = sample_plane(
                backward,
                backward_stride,
                backward_origin_offset,
                x,
                y,
                (*get_dbg(vx_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                (*get_dbg(vy_full_bb, vector_index) as i32 * (256 - time256)) >> 8,
                pel,
            );

            let min_fb = min(dst_b, dst_f);
            let max_fb = max(dst_b, dst_f);
            let median_bb = max(min_fb, min(dst_bb, max_fb));
            let median_ff = max(min_fb, min(dst_ff, max_fb));
            let mask_f = *get_dbg(mask_f, vector_index) as i32;
            let mask_b = *get_dbg(mask_b, vector_index) as i32;
            let value = (((median_bb * mask_f + dst_f * (255 - mask_f) + 255) >> 8)
                * (256 - time256)
                + ((median_ff * mask_b + dst_b * (255 - mask_b) + 255) >> 8) * time256)
                >> 8;
            *get_dbg_mut(dst, y * dst_stride + x) = T::from_u32_or_max_value(value as u32);
        }
    }
}

struct InterpolationVectors {
    vx_full: Vec<i16>,
    vy_full: Vec<i16>,
}

struct InterpolationField {
    vectors: InterpolationVectors,
    mask_full: Vec<u8>,
}

fn resize_vector_pair(
    upsizer: &SimpleResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    height: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
) -> InterpolationVectors {
    let mut vx_full = vec![0i16; vec_pitch.get() * height.get()];
    let mut vy_full = vec![0i16; vec_pitch.get() * height.get()];
    upsizer.resize_i16(&mut vx_full, vec_pitch, vx_small, blk_stride, true);
    upsizer.resize_i16(&mut vy_full, vec_pitch, vy_small, blk_stride, false);
    InterpolationVectors { vx_full, vy_full }
}

fn resize_interpolation_field(
    upsizer: &SimpleResize,
    blk_stride: NonZeroUsize,
    vec_pitch: NonZeroUsize,
    height: NonZeroUsize,
    vx_small: &[i16],
    vy_small: &[i16],
    mask_small: &[u8],
) -> InterpolationField {
    let vectors = resize_vector_pair(upsizer, blk_stride, vec_pitch, height, vx_small, vy_small);
    let mut mask_full = vec![0u8; vec_pitch.get() * height.get()];
    upsizer.resize_u8(&mut mask_full, vec_pitch, mask_small, blk_stride, false);
    InterpolationField { vectors, mask_full }
}

impl<'core> FlowFPS<'core> {
    pub fn new(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: &Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mask: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Self> {
        let maskmode = mask.unwrap_or(2);
        let ml = ml.unwrap_or(100.0);
        let blend = blend.is_none_or(|value| value > 0);
        let mut thscd1 = thscd1.map_or(MV_DEFAULT_SCD1, |value| value as u64);
        let mut thscd2 = thscd2.map_or(MV_DEFAULT_SCD2, |value| value as u64);

        ensure!(
            (0..=2).contains(&maskmode),
            "FlowFPS: mask must be 0, 1, or 2."
        );
        ensure!(ml > 0.0, "FlowFPS: ml must be greater than 0.");

        let (super_height, super_hpad, super_pel) = read_flow_fps_super_props(super_clip)?;
        let mvbw_data = MVAnalysisData::from_vector_clip(&mvbw, "FlowFPS", "mvbw")?;
        let mvfw_data = MVAnalysisData::from_vector_clip(&mvfw, "FlowFPS", "mvfw")?;

        mvbw_data.scale_thscd(&mut thscd1, &mut thscd2, "FlowFPS")?;
        mvbw_data.check_similarity(&mvfw_data, "FlowFPS", "mvbw", "mvfw")?;

        ensure!(
            mvbw_data.delta_frame > 0 && mvfw_data.delta_frame > 0,
            "FlowFPS: cannot use motion vectors with absolute frame references."
        );
        ensure!(
            mvbw_data.delta_frame == mvfw_data.delta_frame,
            "FlowFPS: mvbw and mvfw must be generated with the same delta."
        );
        ensure!(
            mvbw_data.is_backward,
            "FlowFPS: mvbw must be generated with isb=True."
        );
        ensure!(
            !mvfw_data.is_backward,
            "FlowFPS: mvfw must be generated with isb=False."
        );

        let finest = if mvbw_data.pel == Subpel::Full {
            super_clip.clone()
        } else {
            let plugin = core
                .get_plugin_by_id(PLUGIN_IDENTIFIER)?
                .expect("our own plugin should exist");
            let mut args = OwnedMap::new(api);
            args.set_node("super_clip", super_clip)?;
            plugin.invoke("Finest", &args)?.get_video_node("clip")?
        };

        let mut info = clip.info();
        let source_num_frames = info.num_frames;
        let format = info.format;
        let resolution = match info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => {
                bail!(
                    "FlowFPS: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
                )
            }
        };

        if format.bits_per_sample() > 16
            || format.sample_type() != SampleType::Integer
            || ![ColorFamily::YUV, ColorFamily::Gray].contains(&format.color_family())
            || format.sub_sampling_w() > 1
            || format.sub_sampling_h() > 1
        {
            bail!(
                "FlowFPS: input clip must be GRAY, 420, 422, 440, or 444, up to 16 bits, with constant dimensions."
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
                    "FlowFPS: The input clip must have a frame rate. Invoke AssumeFPS if necessary."
                )
            }
        };

        let requested_num = num.unwrap_or(25);
        let requested_den = den.unwrap_or(1);
        let (target_num, target_den) =
            resolve_target_fps(source_fps, requested_num, requested_den)?;

        let fa = target_den
            .checked_mul(source_fps.numerator)
            .ok_or_else(|| anyhow!("FlowFPS: fps ratio overflow."))?;
        let fb = target_num
            .checked_mul(source_fps.denominator)
            .ok_or_else(|| anyhow!("FlowFPS: fps ratio overflow."))?;
        let (fa, fb) = reduce_fraction(fa, fb);

        info.framerate = Property::Constant(Framerate {
            numerator: target_num,
            denominator: target_den,
        });
        info.num_frames = output_num_frames(info.num_frames, fa, fb);

        ensure!(
            mvbw_data.width.get() == resolution.width
                && mvbw_data.height.get() == resolution.height,
            "FlowFPS: inconsistent source and vector frame size."
        );

        let super_resolution = match super_clip.info().resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("super clip from mv.Super must be constant"),
        };
        let super_width = super_resolution.width;

        let vectors_super_width = super_hpad
            .checked_mul(2)
            .and_then(|padding| super_width.checked_sub(padding))
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;

        ensure!(
            mvbw_data.height == super_height
                && mvbw_data.width.get() == vectors_super_width
                && mvbw_data.pel == super_pel,
            "FlowFPS: wrong source or super clip frame size."
        );

        ensure!(
            mvbw_data.width.get() + mvbw_data.h_padding * 2 == super_width
                && mvbw_data.height.get() + mvbw_data.v_padding * 2 <= super_resolution.height,
            "FlowFPS: inconsistent clips frame size! Incomprehensible error messages are the best, right?"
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
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let blk_y_padded = NonZeroUsize::new(blk_y_padded)
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;

        let width_padded = NonZeroUsize::new(
            blk_x_padded.get() * (mvbw_data.blk_size_x.get() - mvbw_data.overlap_x)
                + mvbw_data.overlap_x,
        )
        .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let height_padded = NonZeroUsize::new(
            blk_y_padded.get() * (mvbw_data.blk_size_y.get() - mvbw_data.overlap_y)
                + mvbw_data.overlap_y,
        )
        .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;

        let x_ratio_uv = NonZeroUsize::from(mvbw_data.x_ratio_uv);
        let y_ratio_uv = NonZeroUsize::from(mvbw_data.y_ratio_uv);
        let width_padded_uv = NonZeroUsize::new(width_padded.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let height_padded_uv = NonZeroUsize::new(height_padded.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let width_uv = NonZeroUsize::new(mvbw_data.width.get() / x_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let height_uv = NonZeroUsize::new(mvbw_data.height.get() / y_ratio_uv.get())
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let v_pitch_y = NonZeroUsize::new((width_padded.get() + 15) & !15)
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;
        let v_pitch_uv = NonZeroUsize::new((width_padded_uv.get() + 15) & !15)
            .ok_or_else(|| anyhow!("FlowFPS: wrong source or super clip frame size."))?;

        let upsizer = SimpleResize::new(
            width_padded,
            height_padded,
            blk_x_padded,
            blk_y_padded,
            mvbw_data.width,
            mvbw_data.height,
            mvbw_data.pel,
        );

        let upsizer_uv = if format.color_family() == ColorFamily::Gray {
            None
        } else {
            Some(SimpleResize::new(
                width_padded_uv,
                height_padded_uv,
                blk_x_padded,
                blk_y_padded,
                width_uv,
                height_uv,
                mvbw_data.pel,
            ))
        };

        Ok(Self {
            node: clip,
            info,
            source_num_frames,
            finest,
            mvbw,
            mvfw,
            mvbw_data,
            mvfw_data,
            maskmode: u8::try_from(maskmode).expect("mask range already validated"),
            ml,
            blend,
            thscd1,
            thscd2,
            blk_x_padded,
            blk_y_padded,
            height_padded,
            height_padded_uv,
            width_uv,
            height_uv,
            h_padding_uv: mvbw_data.h_padding / x_ratio_uv.get(),
            v_padding_uv: mvbw_data.v_padding / y_ratio_uv.get(),
            v_pitch_y,
            v_pitch_uv,
            upsizer,
            upsizer_uv,
            fa,
            fb,
        })
    }

    fn get_frame_internal<T: Pixel>(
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

        let in_range =
            window.nleft < self.source_num_frames && window.nright < self.source_num_frames;

        if !in_range {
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

        let mut fgop_f = FakeGroupOfPlanes::new(&self.mvfw_data);
        let mut fgop_b = FakeGroupOfPlanes::new(&self.mvbw_data);

        let mvf = self
            .mvfw
            .get_frame_filter(context, window.nright)
            .expect("frame is present");
        fgop_f.update(mvf.props().get_data(PROP_VECTORS)?)?;
        let is_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
        drop(mvf);

        let mvb = self
            .mvbw
            .get_frame_filter(context, window.nleft)
            .expect("frame is present");
        fgop_b.update(mvb.props().get_data(PROP_VECTORS)?)?;
        let is_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
        drop(mvb);

        if !(is_usable_b && is_usable_f) {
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
            .finest
            .get_frame_filter(context, window.nleft)
            .expect("frame is present");
        let reference = self
            .finest
            .get_frame_filter(context, window.nright)
            .expect("frame is present");

        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowFPS: variable resolution not supported"),
        };

        // SAFETY: all written planes are fully initialized before returning `dst`.
        let mut dst = unsafe {
            FrameRefMut::new_uninitialized(core, Some(&src), self.info.format, resolution)
        };

        let (mut vx_small_y_b, mut vy_small_y_b) = make_vector_small_masks(
            &fgop_b,
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
        );
        let (mut vx_small_y_f, mut vy_small_y_f) = make_vector_small_masks(
            &fgop_f,
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
        );

        check_and_pad_small_vectors(
            &mut vx_small_y_b,
            &mut vy_small_y_b,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
        );
        check_and_pad_small_vectors(
            &mut vx_small_y_f,
            &mut vy_small_y_f,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let mut mask_small_b = make_vector_occlusion_mask_time(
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
        );
        let mut mask_small_f = make_vector_occlusion_mask_time(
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
        );

        check_and_pad_mask_small(
            &mut mask_small_b,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvbw_data.blk_x.get(),
            self.mvbw_data.blk_y.get(),
        );
        check_and_pad_mask_small(
            &mut mask_small_f,
            self.blk_x_padded.get(),
            self.blk_y_padded.get(),
            self.mvfw_data.blk_x.get(),
            self.mvfw_data.blk_y.get(),
        );

        let field_y_b = resize_interpolation_field(
            &self.upsizer,
            self.blk_x_padded,
            self.v_pitch_y,
            self.height_padded,
            &vx_small_y_b,
            &vy_small_y_b,
            &mask_small_b,
        );
        let field_y_f = resize_interpolation_field(
            &self.upsizer,
            self.blk_x_padded,
            self.v_pitch_y,
            self.height_padded,
            &vx_small_y_f,
            &vy_small_y_f,
            &mask_small_f,
        );

        #[allow(clippy::type_complexity)]
        let mut extra_small_y: Option<(Vec<i16>, Vec<i16>, Vec<i16>, Vec<i16>)> = None;
        let mut use_extra = false;

        if self.maskmode == 2 {
            let mvff = self
                .mvfw
                .get_frame_filter(context, window.nleft)
                .expect("frame is present");
            fgop_f.update(mvff.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_f = fgop_f.is_usable(self.thscd1, self.thscd2);
            drop(mvff);

            let mvbb = self
                .mvbw
                .get_frame_filter(context, window.nright)
                .expect("frame is present");
            fgop_b.update(mvbb.props().get_data(PROP_VECTORS)?)?;
            let extra_usable_b = fgop_b.is_usable(self.thscd1, self.thscd2);
            drop(mvbb);

            if extra_usable_b && extra_usable_f {
                let (mut vx_small_y_bb, mut vy_small_y_bb) = make_vector_small_masks(
                    &fgop_b,
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                );
                let (mut vx_small_y_ff, mut vy_small_y_ff) = make_vector_small_masks(
                    &fgop_f,
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                );

                check_and_pad_small_vectors(
                    &mut vx_small_y_bb,
                    &mut vy_small_y_bb,
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                    self.mvbw_data.blk_x.get(),
                    self.mvbw_data.blk_y.get(),
                );
                check_and_pad_small_vectors(
                    &mut vx_small_y_ff,
                    &mut vy_small_y_ff,
                    self.blk_x_padded.get(),
                    self.blk_y_padded.get(),
                    self.mvfw_data.blk_x.get(),
                    self.mvfw_data.blk_y.get(),
                );

                use_extra = true;
                extra_small_y = Some((vx_small_y_bb, vy_small_y_bb, vx_small_y_ff, vy_small_y_ff));
            }
        }

        {
            let ref_stride = reference.stride(0) / size_of::<T>();
            let src_stride = src.stride(0) / size_of::<T>();
            let dst_stride = dst.stride(0) / size_of::<T>();
            let backward_origin_offset =
                (ref_stride * self.mvbw_data.v_padding * self.mvbw_data.pel as usize
                    + self.mvbw_data.h_padding * self.mvbw_data.pel as usize)
                    as isize;
            let forward_origin_offset =
                (src_stride * self.mvbw_data.v_padding * self.mvbw_data.pel as usize
                    + self.mvbw_data.h_padding * self.mvbw_data.pel as usize)
                    as isize;

            let dst_plane = plane_with_padding_mut::<T>(&mut dst, 0)?;
            let ref_plane = plane_with_padding::<T>(&reference, 0)?;
            let src_plane = plane_with_padding::<T>(&src, 0)?;

            match self.maskmode {
                0 => flow_inter_simple(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    backward_origin_offset,
                    src_plane,
                    src_stride,
                    forward_origin_offset,
                    &field_y_b.vectors.vx_full,
                    &field_y_f.vectors.vx_full,
                    &field_y_b.vectors.vy_full,
                    &field_y_f.vectors.vy_full,
                    &field_y_b.mask_full,
                    &field_y_f.mask_full,
                    self.v_pitch_y.get(),
                    self.mvbw_data.width.get(),
                    self.mvbw_data.height.get(),
                    window.time256,
                    self.mvbw_data.pel,
                ),
                1 => flow_inter(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    backward_origin_offset,
                    src_plane,
                    src_stride,
                    forward_origin_offset,
                    &field_y_b.vectors.vx_full,
                    &field_y_f.vectors.vx_full,
                    &field_y_b.vectors.vy_full,
                    &field_y_f.vectors.vy_full,
                    &field_y_b.mask_full,
                    &field_y_f.mask_full,
                    self.v_pitch_y.get(),
                    self.mvbw_data.width.get(),
                    self.mvbw_data.height.get(),
                    window.time256,
                    self.mvbw_data.pel,
                ),
                2 if use_extra => {
                    let (vx_small_y_bb, vy_small_y_bb, vx_small_y_ff, vy_small_y_ff) =
                        extra_small_y
                            .as_ref()
                            .expect("extra vectors exist when mode 2 extra path is usable");
                    let vectors_bb = resize_vector_pair(
                        &self.upsizer,
                        self.blk_x_padded,
                        self.v_pitch_y,
                        self.height_padded,
                        vx_small_y_bb,
                        vy_small_y_bb,
                    );
                    let vectors_ff = resize_vector_pair(
                        &self.upsizer,
                        self.blk_x_padded,
                        self.v_pitch_y,
                        self.height_padded,
                        vx_small_y_ff,
                        vy_small_y_ff,
                    );

                    flow_inter_extra(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_y_b.vectors.vx_full,
                        &field_y_f.vectors.vx_full,
                        &field_y_b.vectors.vy_full,
                        &field_y_f.vectors.vy_full,
                        &field_y_b.mask_full,
                        &field_y_f.mask_full,
                        self.v_pitch_y.get(),
                        self.mvbw_data.width.get(),
                        self.mvbw_data.height.get(),
                        window.time256,
                        self.mvbw_data.pel,
                        &vectors_bb.vx_full,
                        &vectors_ff.vx_full,
                        &vectors_bb.vy_full,
                        &vectors_ff.vy_full,
                    );
                }
                2 => flow_inter_simple(
                    dst_plane,
                    dst_stride,
                    ref_plane,
                    ref_stride,
                    backward_origin_offset,
                    src_plane,
                    src_stride,
                    forward_origin_offset,
                    &field_y_b.vectors.vx_full,
                    &field_y_f.vectors.vx_full,
                    &field_y_b.vectors.vy_full,
                    &field_y_f.vectors.vy_full,
                    &field_y_b.mask_full,
                    &field_y_f.mask_full,
                    self.v_pitch_y.get(),
                    self.mvbw_data.width.get(),
                    self.mvbw_data.height.get(),
                    window.time256,
                    self.mvbw_data.pel,
                ),
                _ => unreachable!("maskmode validated in constructor"),
            }
        }

        if let Some(upsizer_uv) = &self.upsizer_uv {
            let vx_small_uv_b =
                vector_small_mask_y_to_uv(&vx_small_y_b, self.mvbw_data.x_ratio_uv.get() as usize);
            let vy_small_uv_b =
                vector_small_mask_y_to_uv(&vy_small_y_b, self.mvbw_data.y_ratio_uv.get() as usize);
            let vx_small_uv_f =
                vector_small_mask_y_to_uv(&vx_small_y_f, self.mvfw_data.x_ratio_uv.get() as usize);
            let vy_small_uv_f =
                vector_small_mask_y_to_uv(&vy_small_y_f, self.mvfw_data.y_ratio_uv.get() as usize);

            let field_uv_b = resize_interpolation_field(
                upsizer_uv,
                self.blk_x_padded,
                self.v_pitch_uv,
                self.height_padded_uv,
                &vx_small_uv_b,
                &vy_small_uv_b,
                &mask_small_b,
            );
            let field_uv_f = resize_interpolation_field(
                upsizer_uv,
                self.blk_x_padded,
                self.v_pitch_uv,
                self.height_padded_uv,
                &vx_small_uv_f,
                &vy_small_uv_f,
                &mask_small_f,
            );

            let extra_vectors_uv = use_extra.then(|| {
                let (vx_small_y_bb, vy_small_y_bb, vx_small_y_ff, vy_small_y_ff) = extra_small_y
                    .as_ref()
                    .expect("extra vectors exist when mode 2 extra path is usable");
                let vx_small_uv_bb = vector_small_mask_y_to_uv(
                    vx_small_y_bb,
                    self.mvbw_data.x_ratio_uv.get() as usize,
                );
                let vy_small_uv_bb = vector_small_mask_y_to_uv(
                    vy_small_y_bb,
                    self.mvbw_data.y_ratio_uv.get() as usize,
                );
                let vx_small_uv_ff = vector_small_mask_y_to_uv(
                    vx_small_y_ff,
                    self.mvfw_data.x_ratio_uv.get() as usize,
                );
                let vy_small_uv_ff = vector_small_mask_y_to_uv(
                    vy_small_y_ff,
                    self.mvfw_data.y_ratio_uv.get() as usize,
                );

                let vectors_bb = resize_vector_pair(
                    upsizer_uv,
                    self.blk_x_padded,
                    self.v_pitch_uv,
                    self.height_padded_uv,
                    &vx_small_uv_bb,
                    &vy_small_uv_bb,
                );
                let vectors_ff = resize_vector_pair(
                    upsizer_uv,
                    self.blk_x_padded,
                    self.v_pitch_uv,
                    self.height_padded_uv,
                    &vx_small_uv_ff,
                    &vy_small_uv_ff,
                );
                (vectors_bb, vectors_ff)
            });

            for plane in [1_usize, 2] {
                let ref_stride = reference.stride(plane) / size_of::<T>();
                let src_stride = src.stride(plane) / size_of::<T>();
                let dst_stride = dst.stride(plane) / size_of::<T>();
                let backward_origin_offset =
                    (ref_stride * self.v_padding_uv * self.mvbw_data.pel as usize
                        + self.h_padding_uv * self.mvbw_data.pel as usize)
                        as isize;
                let forward_origin_offset =
                    (src_stride * self.v_padding_uv * self.mvbw_data.pel as usize
                        + self.h_padding_uv * self.mvbw_data.pel as usize)
                        as isize;
                let dst_plane = plane_with_padding_mut::<T>(&mut dst, plane)?;
                let ref_plane = plane_with_padding::<T>(&reference, plane)?;
                let src_plane = plane_with_padding::<T>(&src, plane)?;

                match self.maskmode {
                    0 => flow_inter_simple(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_uv_b.vectors.vx_full,
                        &field_uv_f.vectors.vx_full,
                        &field_uv_b.vectors.vy_full,
                        &field_uv_f.vectors.vy_full,
                        &field_uv_b.mask_full,
                        &field_uv_f.mask_full,
                        self.v_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        window.time256,
                        self.mvbw_data.pel,
                    ),
                    1 => flow_inter(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_uv_b.vectors.vx_full,
                        &field_uv_f.vectors.vx_full,
                        &field_uv_b.vectors.vy_full,
                        &field_uv_f.vectors.vy_full,
                        &field_uv_b.mask_full,
                        &field_uv_f.mask_full,
                        self.v_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        window.time256,
                        self.mvbw_data.pel,
                    ),
                    2 if use_extra => {
                        let (vectors_bb, vectors_ff) = extra_vectors_uv
                            .as_ref()
                            .expect("extra uv vectors exist when mode 2 extra path is usable");
                        flow_inter_extra(
                            dst_plane,
                            dst_stride,
                            ref_plane,
                            ref_stride,
                            backward_origin_offset,
                            src_plane,
                            src_stride,
                            forward_origin_offset,
                            &field_uv_b.vectors.vx_full,
                            &field_uv_f.vectors.vx_full,
                            &field_uv_b.vectors.vy_full,
                            &field_uv_f.vectors.vy_full,
                            &field_uv_b.mask_full,
                            &field_uv_f.mask_full,
                            self.v_pitch_uv.get(),
                            self.width_uv.get(),
                            self.height_uv.get(),
                            window.time256,
                            self.mvbw_data.pel,
                            &vectors_bb.vx_full,
                            &vectors_ff.vx_full,
                            &vectors_bb.vy_full,
                            &vectors_ff.vy_full,
                        );
                    }
                    2 => flow_inter_simple(
                        dst_plane,
                        dst_stride,
                        ref_plane,
                        ref_stride,
                        backward_origin_offset,
                        src_plane,
                        src_stride,
                        forward_origin_offset,
                        &field_uv_b.vectors.vx_full,
                        &field_uv_f.vectors.vx_full,
                        &field_uv_b.vectors.vy_full,
                        &field_uv_f.vectors.vy_full,
                        &field_uv_b.mask_full,
                        &field_uv_f.mask_full,
                        self.v_pitch_uv.get(),
                        self.width_uv.get(),
                        self.height_uv.get(),
                        window.time256,
                        self.mvbw_data.pel,
                    ),
                    _ => unreachable!("maskmode validated in constructor"),
                }
            }
        }

        self.set_duration_props(&mut dst)?;
        Ok(dst.into())
    }

    fn blended_fallback<T: Pixel>(
        &self,
        core: CoreRef<'core>,
        src: &FrameRef<'core>,
        reference: &FrameRef<'core>,
        time256: i32,
    ) -> Result<FrameRef<'core>> {
        let resolution = match self.info.resolution {
            Property::Constant(resolution) => resolution,
            Property::Variable => bail!("FlowFPS: variable resolution not supported"),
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

    fn output_duration(&self) -> Result<(i64, i64)> {
        let framerate = match self.info.framerate {
            Property::Constant(framerate) => framerate,
            Property::Variable => bail!("FlowFPS: output framerate must be constant"),
        };
        let duration_num = i64::try_from(framerate.denominator)
            .map_err(|_| anyhow!("FlowFPS: output duration numerator overflow."))?;
        let duration_den = i64::try_from(framerate.numerator)
            .map_err(|_| anyhow!("FlowFPS: output duration denominator overflow."))?;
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
}

impl<'core> Filter<'core> for FlowFPS<'core> {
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
            if self.maskmode == 2 {
                self.mvfw.request_frame_filter(context, window.nleft);
            }
            self.mvfw.request_frame_filter(context, window.nright);
            self.mvbw.request_frame_filter(context, window.nleft);
            if self.maskmode == 2 {
                self.mvbw.request_frame_filter(context, window.nright);
            }

            self.finest.request_frame_filter(context, window.nleft);
            self.finest.request_frame_filter(context, window.nright);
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
            _ => bail!("FlowFPS: does not support clips greater than 16 bits"),
        })
    }
}
