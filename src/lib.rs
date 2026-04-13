// Performance
#![warn(clippy::clear_with_drain)]
#![warn(clippy::format_collect)]
#![warn(clippy::format_push_string)]
#![warn(clippy::imprecise_flops)]
#![warn(clippy::inefficient_to_string)]
#![warn(clippy::inline_always)]
#![warn(clippy::iter_with_drain)]
#![warn(clippy::large_include_file)]
#![warn(clippy::large_types_passed_by_value)]
#![deny(clippy::linkedlist)]
#![deny(clippy::disallowed_methods)]
#![warn(clippy::indexing_slicing, reason = "use get_dbg instead")]
#![allow(
    clippy::manual_div_ceil,
    reason = "Can result in worse code generation: https://github.com/rust-lang/rust-clippy/issues/14944"
)]
#![warn(clippy::missing_const_for_fn)]
#![warn(clippy::mutex_atomic)]
#![warn(clippy::mutex_integer)]
#![warn(clippy::naive_bytecount)]
#![warn(clippy::needless_bitwise_bool)]
#![warn(clippy::needless_collect)]
#![warn(clippy::needless_pass_by_value)]
#![warn(clippy::non_std_lazy_statics)]
#![warn(clippy::non_zero_suggestions)]
#![warn(clippy::or_fun_call)]
#![warn(clippy::rc_buffer)]
#![warn(clippy::redundant_clone)]
#![warn(clippy::ref_option)]
#![warn(clippy::set_contains_or_insert)]
#![warn(clippy::stable_sort_primitive)]
#![warn(clippy::string_lit_chars_any)]
#![warn(clippy::suboptimal_flops)]
#![warn(clippy::trivial_regex)]
#![warn(clippy::trivially_copy_pass_by_ref)]
#![warn(clippy::unnecessary_box_returns)]
#![warn(clippy::unnecessary_join)]
#![warn(clippy::unused_async)]
#![warn(clippy::verbose_file_reads)]
// Readability/Code Intention
#![warn(clippy::checked_conversions)]
#![warn(clippy::clone_on_ref_ptr)]
#![warn(clippy::cloned_instead_of_copied)]
#![warn(clippy::enum_glob_use)]
#![warn(clippy::equatable_if_let)]
#![warn(clippy::filter_map_next)]
#![warn(clippy::flat_map_option)]
#![warn(clippy::if_then_some_else_none)]
#![warn(clippy::implicit_clone)]
#![warn(clippy::inconsistent_struct_constructor)]
#![warn(clippy::invalid_upcast_comparisons)]
#![warn(clippy::iter_filter_is_ok)]
#![warn(clippy::iter_filter_is_some)]
#![warn(clippy::iter_on_empty_collections)]
#![warn(clippy::iter_on_single_items)]
#![warn(clippy::macro_use_imports)]
#![warn(clippy::manual_assert)]
#![warn(clippy::manual_instant_elapsed)]
#![warn(clippy::manual_is_power_of_two)]
#![warn(clippy::manual_is_variant_and)]
#![warn(clippy::manual_let_else)]
#![warn(clippy::manual_string_new)]
#![warn(clippy::map_unwrap_or)]
#![warn(clippy::map_with_unused_argument_over_ranges)]
#![warn(clippy::match_bool)]
#![warn(clippy::mod_module_files)]
#![warn(clippy::needless_continue)]
#![warn(clippy::needless_pass_by_ref_mut)]
#![warn(clippy::option_as_ref_cloned)]
#![warn(clippy::option_if_let_else)]
#![warn(clippy::pathbuf_init_then_push)]
#![warn(clippy::precedence_bits)]
#![warn(clippy::range_minus_one)]
#![warn(clippy::range_plus_one)]
#![warn(clippy::redundant_test_prefix)]
#![warn(clippy::ref_option_ref)]
#![warn(clippy::semicolon_if_nothing_returned)]
#![warn(clippy::tests_outside_test_module)]
#![warn(clippy::transmute_ptr_to_ptr)]
#![warn(clippy::unused_peekable)]
#![warn(clippy::unused_rounding)]
#![warn(clippy::verbose_bit_mask)]
#![warn(clippy::zero_sized_map_values)]
// Correctness/Safety
#![warn(clippy::case_sensitive_file_extension_comparisons)]
#![deny(clippy::cfg_not_test)]
#![warn(clippy::collection_is_never_read)]
#![warn(clippy::create_dir)]
#![warn(clippy::dbg_macro)]
#![deny(clippy::debug_assert_with_mut_call)]
#![deny(clippy::expl_impl_clone_on_copy)]
#![warn(clippy::filetype_is_file)]
#![warn(clippy::future_not_send)]
#![warn(clippy::ignore_without_reason)]
#![warn(clippy::infinite_loop)]
#![warn(clippy::large_futures)]
#![warn(clippy::large_stack_arrays)]
#![warn(clippy::large_stack_frames)]
#![warn(clippy::manual_midpoint)]
#![warn(clippy::maybe_infinite_iter)]
#![warn(clippy::mem_forget)]
#![warn(clippy::mismatching_type_param_order)]
#![warn(clippy::mixed_read_write_in_expression)]
#![warn(clippy::mut_mut)]
#![deny(clippy::non_send_fields_in_send_ty)]
#![warn(clippy::path_buf_push_overwrite)]
#![warn(clippy::rc_mutex)]
#![warn(clippy::read_zero_byte_vec)]
#![deny(clippy::significant_drop_in_scrutinee)]
#![warn(clippy::str_split_at_newline)]
#![warn(clippy::string_slice)]
#![warn(clippy::suspicious_operation_groupings)]
#![warn(clippy::suspicious_xor_used_as_pow)]
#![warn(clippy::transmute_undefined_repr)]
#![warn(clippy::undocumented_unsafe_blocks)]
#![warn(clippy::unnecessary_debug_formatting)]
#![warn(clippy::unwrap_used)]
// Annoyances
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::uninlined_format_args)]
#![allow(unsafe_op_in_unsafe_fn)]

use anyhow::Error;
use filters::{Analyse, Super};
use vapoursynth::{
    api::API,
    core::CoreRef,
    export_vapoursynth_plugin, make_filter_function,
    node::Node,
    plugins::{Filter, FilterArgument, Metadata},
};

use crate::filters::{Compensate, Degrain, Finest, Mask, Recalculate};

#[cfg(test)]
#[macro_use]
mod tests;

#[cfg(feature = "bench")]
pub mod average;
#[cfg(feature = "bench")]
pub mod copy;
#[cfg(feature = "bench")]
pub mod dct;
#[cfg(feature = "bench")]
pub mod degrain;
#[cfg(feature = "bench")]
pub mod fake;
#[cfg(feature = "bench")]
pub mod filters;
#[cfg(feature = "bench")]
pub mod group_of_planes;
#[cfg(feature = "bench")]
pub mod limit;
#[cfg(feature = "bench")]
pub mod luma;
#[cfg(feature = "bench")]
pub mod mv;
#[cfg(feature = "bench")]
pub mod mv_frame;
#[cfg(feature = "bench")]
pub mod mv_gof;
#[cfg(feature = "bench")]
pub mod mv_plane;
#[cfg(feature = "bench")]
pub mod overlaps;
#[cfg(feature = "bench")]
pub mod pad;
#[cfg(feature = "bench")]
pub mod params;
#[cfg(feature = "bench")]
pub mod plane_of_blocks;
#[cfg(feature = "bench")]
pub mod reduce;
#[cfg(feature = "bench")]
pub mod refine;
#[cfg(feature = "bench")]
pub mod resize;
#[cfg(feature = "bench")]
pub mod sad;
#[cfg(feature = "bench")]
pub mod satd;
#[cfg(feature = "bench")]
pub mod util;

#[cfg(not(feature = "bench"))]
mod average;
#[cfg(not(feature = "bench"))]
mod copy;
#[cfg(not(feature = "bench"))]
mod dct;
#[cfg(not(feature = "bench"))]
mod degrain;
#[cfg(not(feature = "bench"))]
mod fake;
#[cfg(not(feature = "bench"))]
mod filters;
#[cfg(not(feature = "bench"))]
mod group_of_planes;
#[cfg(not(feature = "bench"))]
mod limit;
#[cfg(not(feature = "bench"))]
mod luma;
#[cfg(not(feature = "bench"))]
mod mv;
#[cfg(not(feature = "bench"))]
mod mv_frame;
#[cfg(not(feature = "bench"))]
mod mv_gof;
#[cfg(not(feature = "bench"))]
mod mv_plane;
#[cfg(not(feature = "bench"))]
mod overlaps;
#[cfg(not(feature = "bench"))]
mod pad;
#[cfg(not(feature = "bench"))]
mod params;
#[cfg(not(feature = "bench"))]
mod plane_of_blocks;
#[cfg(not(feature = "bench"))]
mod reduce;
#[cfg(not(feature = "bench"))]
mod refine;
#[cfg(not(feature = "bench"))]
mod resize;
#[cfg(not(feature = "bench"))]
mod sad;
#[cfg(not(feature = "bench"))]
mod satd;
#[cfg(not(feature = "bench"))]
mod util;

mod simd;
mod trace_support;

pub const PLUGIN_IDENTIFIER: &str = "com.soichiro.zoomvtools";
pub const PLUGIN_NAME: &str = "zoomvtools";

// # Analyse
//
// Performs block-matching motion estimation on a prepared super clip, producing
// motion vector data for use by compensation functions.
//
// The motion vectors describe how blocks of pixels move between frames. These
// vectors can then be used by other filters for tasks like temporal denoising,
// frame interpolation, or motion compensation.
//
// # Arguments
//
// * `super_clip` - The hierarchical super clip created by the Super filter. This
//   provides the multi-resolution representation needed for hierarchical motion search.
//
// * `blksize` - Horizontal block size in pixels. Valid values: 4, 8, 16, 32.
//   Larger blocks are less sensitive to noise and faster, but less accurate for
//   complex motion. Default: 8.
//
// * `blksizev` - Vertical block size in pixels. Valid values: 4, 8, 16, 32.
//   Default: same as `blksize`.
//
// * `levels` - Number of hierarchical levels to use for motion search. 0 means
//   use all available levels from the super clip. Positive values specify exact
//   number of levels. Default: 0.
//
// * `search` - Motion search algorithm:
//   - 0: OneTimeSearch - single step search, `searchparam` is the step size
//   - 1: NStepSearch - N-step search where N = `searchparam`
//   - 2: Logarithmic/Diamond search
//   - 3: Exhaustive search - slowest but finds best SAD match
//   - 4: Hexagon search (default) - good balance of speed and quality
//   - 5: UMH (Uneven Multi Hexagon) search - similar to x264
//   - 6: Horizontal exhaustive search
//   - 7: Vertical exhaustive search
//   Default: 4.
//
// * `searchparam` - Search parameter controlling radius or step size depending
//   on search algorithm. Default: 2.
//
// * `pelsearch` - Subpixel search radius at finest level. Default: 0.
//
// * `isb` - Search direction as boolean (0/1). When false (0), performs forward
//   search (motion from previous frame to current). When true (1), performs
//   backward search (motion from following frame to current). Default: 0 (false).
//
// * `lambda` - Motion vector coherence penalty. Higher values produce smoother,
//   more coherent vector fields at the cost of potentially higher SAD. Default
//   depends on `truemotion`: 0 when false, `1000 * blksize * blksizev / 64` when true.
//
// * `chroma` - Whether to include chroma planes in SAD calculations (0/1).
//   Default: 1 (true).
//
// * `delta` - Frame interval for motion search. 1 means adjacent frames, 2 means
//   every other frame, etc. Negative or zero values specify a fixed reference
//   frame index. Default: 1.
//
// * `truemotion` - Preset mode as boolean (0/1). When true (1), optimizes for
//   coherent, physically plausible motion fields. When false (0), optimizes
//   purely for lowest SAD values. This affects defaults for lambda, lsad, pnew,
//   plevel, and global. Default: 1 (true).
//
// * `lsad` - SAD limit for lambda usage. Lambda penalty is reduced when the
//   predictor's SAD exceeds this threshold. Default: 400 when truemotion=false,
//   1200 when truemotion=true.
//
// * `plevel` - Lambda level scaling mode:
//   - 0: No scaling
//   - 1: Linear scaling with hierarchical level
//   - 2: Quadratic scaling with hierarchical level
//   Default: 0 when truemotion=false, 1 when truemotion=true.
//
// * `global` - Whether to estimate and use global motion (pan/shift) as an
//   additional predictor (0/1). Only estimates translation, not zoom or rotation.
//   Default: 0 (false) when truemotion=false, 1 (true) when truemotion=true.
//
// * `pnew` - Relative penalty (scaled to 256) for accepting a new candidate
//   vector. A new vector must have `SAD + SAD * pnew / 256` lower than the
//   current best to be accepted. Default: 0 when truemotion=false, 50 when
//   truemotion=true.
//
// * `pzero` - Relative penalty (scaled to 256) for the zero vector. Prevents
//   replacing good predictors with zero vectors that have only slightly better
//   SAD. Default: same as `pnew`.
//
// * `pglobal` - Relative penalty (scaled to 256) for the global motion vector
//   predictor. Default: 0.
//
// * `overlap` - Horizontal block overlap in pixels. Must be even and at most
//   half of `blksize`. Overlapping blocks provide finer motion detail. Default: 0.
//
// * `overlapv` - Vertical block overlap in pixels. Must be even and at most
//   half of `blksizev`. Default: same as `overlap`.
//
// * `divide` - Post-processing block division mode:
//   - 0: No division
//   - 1: Divide each block into 4 subblocks, assign original vector to all
//   - 2: Divide blocks and assign median vectors to subblocks
//   Default: 0.
//
// * `badsad` - SAD threshold for identifying "bad" blocks that need extended
//   search. Value is scaled to 8x8 block size. Default: 10000 (effectively
//   disabled). Recommended: 1000-2000 for noisy content.
//
// * `badrange` - Extended search radius for bad blocks (in pixels). Positive
//   values use UMH search, negative values use exhaustive search. Default: 24.
//
// * `meander` - Whether to alternate block scan direction in rows (0/1). When
//   true, scans left-to-right then right-to-left alternately, which can improve
//   motion field coherence. Default: 1 (true).
//
// * `trymany` - Whether to try starting searches from multiple predictors at
//   coarser levels (0/1). Default: 0 (false).
//
// * `fields` - Whether the input is field-based video (0/1). When true and
//   pel=2, automatically corrects motion vectors for vertical field shift.
//   Default: 0 (false).
//
// * `tff` - Top field first flag for field-based video (0/1). Only used when
//   `fields` is true. Indicates field order for proper motion vector correction.
//
// * `search_coarse` - Search algorithm to use at coarse (non-finest) hierarchical
//   levels. Uses same values as `search`. Default: 3 (exhaustive).
//
// * `dct` - Block difference calculation mode:
//   - 0: SAD (Sum of Absolute Differences) - spatial domain
//   - 1-4: Various DCT-based metrics for handling brightness changes
//   - 5-10: SATD (Sum of Absolute Transformed Differences) variants
//   Default: 0.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
//
// * `clip` - Alternative clip for analysis. Exists for compatibility with
//   original MVTools; this parameter was never used in the original plugin.
make_filter_function! {
    AnalyseFunction, "Analyse"
    fn create_analyse<'core>(
        _api: API,
        _core: CoreRef<'core>,
        super_clip: Node<'core>,
        blksize: Option<i64>,
        blksizev: Option<i64>,
        levels: Option<i64>,
        search: Option<i64>,
        searchparam: Option<i64>,
        pelsearch: Option<i64>,
        isb: Option<i64>,
        lambda: Option<i64>,
        chroma: Option<i64>,
        delta: Option<i64>,
        truemotion: Option<i64>,
        lsad: Option<i64>,
        plevel: Option<i64>,
        global: Option<i64>,
        pnew: Option<i64>,
        pzero: Option<i64>,
        pglobal: Option<i64>,
        overlap: Option<i64>,
        overlapv: Option<i64>,
        divide: Option<i64>,
        badsad: Option<i64>,
        badrange: Option<i64>,
        opt: Option<i64>,
        meander: Option<i64>,
        trymany: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
        search_coarse: Option<i64>,
        dct: Option<i64>,
        clip: Option<Node<'core>>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvanalyse = Analyse::new(
            super_clip,
            blksize,
            blksizev,
            levels,
            search,
            searchparam,
            pelsearch,
            isb,
            lambda,
            chroma,
            delta,
            truemotion,
            lsad,
            plevel,
            global,
            pnew,
            pzero,
            pglobal,
            overlap,
            overlapv,
            divide,
            badsad,
            badrange,
            meander,
            trymany,
            fields,
            tff,
            search_coarse,
            dct,
        )?;

        Ok(Some(Box::new(mvanalyse)))
    }
}

// # Compensate
//
// Performs full motion compensation of a frame using motion vectors produced by
// Analyse. Blocks from the reference frame are moved along their motion vectors
// to reach their positions in the current frame.
//
// Motion compensation creates a frame where every object is placed in the same
// position as in the current frame. This enables strong temporal denoising even
// for fast-moving objects without producing artifacts and ghosting. The compensated
// frame can be used directly or combined with other frames for various processing
// tasks.
//
// Overlapped blocks processing is implemented as windowed block summation to reduce
// blocking artifacts. Overlap values up to blksize/2 are supported.
//
// # Arguments
//
// * `clip` - Source video clip to be compensated.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `vectors` - Motion vectors clip produced by Analyse. These vectors describe
//   how blocks should be moved from the reference frame to the current frame.
//
// * `scbehavior` - Scene change behavior as boolean (0/1). When true (1), the
//   frame is left unchanged on scene change. When false (0), the reference frame
//   is copied into the current one. Same behavior applies to right and bottom
//   padded areas. Default: 1 (true).
//
// * `thsad` - SAD threshold for safe (dummy) compensation. If a block's SAD
//   exceeds this threshold, the block is considered "bad" and the source block
//   is used instead of the compensated block. Value is scaled to block size 8x8.
//   Default: 10000 (effectively disabled). Recommended: 200-1000 for filtering.
//
// * `fields` - Whether the input is field-based video (0/1). When true and
//   pel=2 or 4, adds appropriate vertical shifts (by half-pixel) of fields.
//   Useful for deinterlacing applications. Default: 0 (false).
//
// * `time` - Percent of motion compensation (0.0-100.0). Defines the time moment
//   between the reference and current frame. 100.0 means full compensation,
//   50.0 means halfway interpolation. Default: 100.0.
//
// * `thscd1` - Scene change detection threshold. SAD threshold that decides
//   whether a block has changed between frames. When a block's SAD exceeds this
//   value, it indicates potential scene change or unreliable motion estimation.
//   Value is scaled to block size 8x8. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Sets how
//   many blocks must change for the frame to be considered a scene change.
//   0 means 0%, 255 means 100%. Default: 130 (~51%).
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
//
// * `tff` - Top field first flag for field-based video (0/1). Only used when
//   `fields` is true. Indicates field order for proper motion vector correction.
make_filter_function! {
    CompensateFunction, "Compensate"
    #[allow(unused_variables)]
    fn create_compensate<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        vectors: Node<'core>,
        scbehavior: Option<i64>,
        thsad: Option<i64>,
        fields: Option<i64>,
        time: Option<f64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvcompensate = Compensate::new(
            clip,
            super_clip,
            vectors,
            scbehavior,
            thsad,
            fields,
            time,
            thscd1,
            thscd2,
            tff,
        )?;

        Ok(Some(Box::new(mvcompensate)))
    }
}

// # Degrain1
//
// Performs temporal denoising with motion compensation using one previous and one
// next frame (temporal radius 1). Blocks from neighboring frames are motion
// compensated and then averaged with the current frame.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation (similar to FFT3DFilter).
//
// This is the fastest Degrain filter but provides the least temporal denoising.
// For stronger denoising, use Degrain2 or Degrain3.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip produced by Analyse (motion from next
//   frame to current frame).
//
// * `mvfw` - Forward motion vectors clip produced by Analyse (motion from previous
//   frame to current frame).
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight (no denoising contribution). Blocks with low SAD
//   receive the highest weight. Value is scaled to 8x8 block size. Low values
//   can result in staggered denoising, high values in ghosting. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes while `thsad` applies to luma. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma (post-process clamp). Prevents
//   artifacts from overly aggressive denoising. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. SAD threshold for identifying
//   changed blocks. Value is scaled to block size 8x8. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Sets how
//   many blocks must change for the frame to be considered a scene change.
//   0 means 0%, 255 means 100%. Default: 130 (~51%).
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain1Function, "Degrain1"
    #[allow(unused_variables)]
    fn create_degrain1<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<1>::new(
            clip,
            super_clip,
            [mvbw],
            [mvfw],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Degrain2
//
// Performs temporal denoising with motion compensation using two previous and two
// next frames (temporal radius 2). Blocks from neighboring frames are motion
// compensated and then averaged with the current frame.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation (similar to FFT3DFilter).
//
// This filter uses twice as many frames as Degrain1, providing stronger temporal
// denoising at the cost of increased computation. For even stronger denoising,
// use Degrain3.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain2Function, "Degrain2"
    #[allow(unused_variables)]
    fn create_degrain2<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        mvbw2: Node<'core>,
        mvfw2: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<2>::new(
            clip,
            super_clip,
            [mvbw, mvbw2],
            [mvfw, mvfw2],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Degrain3
//
// Performs temporal denoising with motion compensation using three previous and three
// next frames (temporal radius 3). Blocks from neighboring frames are motion
// compensated and then averaged with the current frame.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation (similar to FFT3DFilter).
//
// This is the strongest and slowest Degrain filter, providing the most aggressive
// temporal denoising by considering six neighboring frames. Use for very noisy
// content where maximum denoising is desired.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain3Function, "Degrain3"
    #[allow(unused_variables)]
    fn create_degrain3<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        mvbw2: Node<'core>,
        mvfw2: Node<'core>,
        mvbw3: Node<'core>,
        mvfw3: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<3>::new(
            clip,
            super_clip,
            [mvbw, mvbw2, mvbw3],
            [mvfw, mvfw2, mvfw3],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Degrain4
//
// Performs temporal denoising with motion compensation using four previous and four
// next frames (temporal radius 4). This extends the Degrain3 approach by considering
// even more temporal context for denoising.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation.
//
// This filter uses eight motion vector clips (four forward, four backward) for
// the widest temporal context. It is significantly slower than Degrain1-3.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.
//
// * `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain4Function, "Degrain4"
    #[allow(unused_variables)]
    fn create_degrain4<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        mvbw2: Node<'core>,
        mvfw2: Node<'core>,
        mvbw3: Node<'core>,
        mvfw3: Node<'core>,
        mvbw4: Node<'core>,
        mvfw4: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<4>::new(
            clip,
            super_clip,
            [mvbw, mvbw2, mvbw3, mvbw4],
            [mvfw, mvfw2, mvfw3, mvfw4],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Degrain5
//
// Performs temporal denoising with motion compensation using five previous and five
// next frames (temporal radius 5). This extends the Degrain4 approach by considering
// five frames of temporal context on each side.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation.
//
// This filter uses ten motion vector clips (five forward, five backward) for
// extensive temporal denoising. It is much slower than the lower Degrain variants.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.
//
// * `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.
//
// * `mvbw5` - Backward motion vectors clip (delta=5) produced by Analyse.
//
// * `mvfw5` - Forward motion vectors clip (delta=5) produced by Analyse.
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain5Function, "Degrain5"
    #[allow(unused_variables)]
    fn create_degrain5<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        mvbw2: Node<'core>,
        mvfw2: Node<'core>,
        mvbw3: Node<'core>,
        mvfw3: Node<'core>,
        mvbw4: Node<'core>,
        mvfw4: Node<'core>,
        mvbw5: Node<'core>,
        mvfw5: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<5>::new(
            clip,
            super_clip,
            [mvbw, mvbw2, mvbw3, mvbw4, mvbw5],
            [mvfw, mvfw2, mvfw3, mvfw4, mvfw5],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Degrain6
//
// Performs temporal denoising with motion compensation using six previous and six
// next frames (temporal radius 6). This provides the maximum temporal context for
// denoising among the Degrain family of filters.
//
// The weighting factors depend on the block's SAD (Sum of Absolute Differences)
// relative to the current frame. Blocks with SAD below `thsad` receive high weight
// and contribute more to the denoised output. Blocks with SAD above `thsad` receive
// zero weight, meaning only the original pixels are used. This prevents ghosting
// artifacts on blocks with unreliable motion estimates.
//
// Overlapped blocks processing is supported and reduces blocking artifacts through
// windowed block summation.
//
// This filter uses twelve motion vector clips (six forward, six backward) for
// the most extensive temporal denoising. It is the slowest Degrain filter and
// should only be used for extremely noisy content where maximum denoising is needed.
//
// # Arguments
//
// * `clip` - Source video clip to be denoised.
//
// * `super_clip` - The hierarchical super clip created by the Super filter. Must
//   match the clip used to generate the motion vectors.
//
// * `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.
//
// * `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.
//
// * `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.
//
// * `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.
//
// * `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.
//
// * `mvbw5` - Backward motion vectors clip (delta=5) produced by Analyse.
//
// * `mvfw5` - Forward motion vectors clip (delta=5) produced by Analyse.
//
// * `mvbw6` - Backward motion vectors clip (delta=6) produced by Analyse.
//
// * `mvfw6` - Forward motion vectors clip (delta=6) produced by Analyse.
//
// * `thsad` - SAD threshold for denoising weight. Blocks with SAD above this
//   threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.
//
// * `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma
//   planes. Default: same as `thsad`.
//
// * `plane` - Color planes to process:
//   - 0: Luma only
//   - 1: Chroma U only
//   - 2: Chroma V only
//   - 3: Both chroma planes
//   - 4: All planes (default)
//
// * `limit` - Maximum pixel value change for luma. Default: 255 (no limit).
//
// * `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.
//
// * `thscd1` - Scene change detection threshold. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    Degrain6Function, "Degrain6"
    #[allow(unused_variables)]
    fn create_degrain6<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        mvbw2: Node<'core>,
        mvfw2: Node<'core>,
        mvbw3: Node<'core>,
        mvfw3: Node<'core>,
        mvbw4: Node<'core>,
        mvfw4: Node<'core>,
        mvbw5: Node<'core>,
        mvfw5: Node<'core>,
        mvbw6: Node<'core>,
        mvfw6: Node<'core>,
        thsad: Option<i64>,
        thsadc: Option<i64>,
        plane: Option<i64>,
        limit: Option<i64>,
        limitc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdegrain = Degrain::<6>::new(
            clip,
            super_clip,
            [mvbw, mvbw2, mvbw3, mvbw4, mvbw5, mvbw6],
            [mvfw, mvfw2, mvfw3, mvfw4, mvfw5, mvfw6],
            thsad,
            thsadc,
            plane,
            limit,
            limitc,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvdegrain)))
    }
}

// # Finest
//
// Extracts the finest hierarchical level from a super clip, returning a video clip
// at the highest resolution available in the multi-resolution pyramid.
//
// The Super filter creates a hierarchical representation of the source video with
// multiple scaled levels for efficient motion estimation. Finest extracts only the
// finest (highest resolution) level from this pyramid, upsampled by the pel factor
// specified during Super creation. This is useful when you need access to the
// high-resolution frame data stored in the super clip for other processing.
//
// The output clip has dimensions `(width + 2*hpad) * pel` by `(height + 2*vpad) * pel`,
// where hpad and vpad are the padding values and pel is the subpixel precision factor
// from the Super filter.
//
// # Arguments
//
// * `super_clip` - The hierarchical super clip created by the Super filter.
//   This clip contains the multi-resolution pyramid data.
//
// * `clip` - Optional source video clip. Exists for compatibility with original
//   MVTools; this parameter is not used in zoomvtools.
make_filter_function! {
    FinestFunction, "Finest"
    #[allow(unused_variables)]
    fn create_finest<'core>(
        _api: API,
        _core: CoreRef<'core>,
        super_clip: Node<'core>,
        clip: Option<Node<'core>>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvfinest = Finest::new(
            super_clip,
        )?;

        Ok(Some(Box::new(mvfinest)))
    }
}

// # Mask
//
// Creates a mask clip from motion vector data. The mask is defined by block
// motion data but is interpolated to fit the full frame size. Mask values range
// from 0 (minimum) to 255 (maximum).
//
// The mask can visualize various aspects of motion estimation quality and
// characteristics, making it useful for debugging motion estimation and for
// selective filtering based on motion.
//
// # Arguments
//
// * `clip` - Source video clip.
//
// * `vectors` - Motion vectors clip produced by Analyse.
//
// * `kind` - Type of mask to create:
//   - 0: Motion mask based on vector length (default). Longer vectors produce
//     higher mask values. Value 0 means no motion, 255 means maximum motion.
//   - 1: SAD mask based on sum of absolute differences. Useful for finding
//     problem areas with unreliable motion estimation.
//   - 2: Occlusion mask showing areas with motion discontinuities (bad blocks
//     due to rupture or tensile motion). Uses normalized sum of positive block
//     motion differences.
//   - 3: Horizontal motion component in pel units, offset by 128 (so 128 = zero
//     horizontal motion, < 128 = leftward, > 128 = rightward).
//   - 4: Vertical motion component in pel units, offset by 128 (so 128 = zero
//     vertical motion, < 128 = upward, > 128 = downward).
//   - 5: Motion colormap where U and V chroma planes show X and Y motion
//     components respectively (in pel units plus 128).
//   Default: 0.
//
// * `ml` - Motion scale parameter. Defines the threshold at which mask values
//   saturate to 255. For kind=0, when vector length equals or exceeds `ml`,
//   output becomes 255. Lower values result in lower mask output for the same
//   motion. Default: 100.0.
//
// * `gamma` - Exponent for the output-to-input relation. Gamma=1.0 gives linear
//   scaling, gamma=2.0 gives quadratic scaling. Use values > 1 to compress the
//   lower range and expand the upper range. Default: 1.0.
//
// * `time` - Percent of motion compensation (0.0-100.0). Defines the time moment
//   between the reference and current frame for partial compensation. Default: 100.0.
//
// * `ysc` - Mask value for scene change frames (0-255). Default: 0.
//
// * `thscd1` - Scene change detection threshold. SAD threshold for identifying
//   changed blocks. Value is scaled to block size 8x8. Default: 400.
//
// * `thscd2` - Scene change detection percentage threshold (0-255). Sets how
//   many blocks must change for the frame to be considered a scene change.
//   0 means 0%, 255 means 100%. Default: 130 (~51%).
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    MaskFunction, "Mask"
    #[allow(unused_variables)]
    fn create_mask<'core>(
        _api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        vectors: Node<'core>,
        ml: Option<f64>,
        gamma: Option<f64>,
        kind: Option<i64>,
        time: Option<f64>,
        ysc: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvmask = Mask::new(
            core,
            clip,
            vectors,
            ml,
            gamma,
            kind,
            time,
            ysc,
            thscd1,
            thscd2
        )?;

        Ok(Some(Box::new(mvmask)))
    }
}

// # Recalculate
//
// Refines and recalculates motion data of previously estimated motion vectors
// with different super clip or new parameters (e.g., smaller block size).
//
// This two-stage method can provide more stable and robust motion estimation.
// The refining occurs at the finest hierarchical level only. Interpolated vectors
// from the old blocks are used as predictors for new vectors, with recalculation
// of SAD values. Only bad quality vectors with SAD above the threshold `thsad`
// will be re-estimated by search.
//
// # Arguments
//
// * `super_clip` - The hierarchical super clip created by the Super filter.
//   This should match the clip used for the original motion vector estimation.
//
// * `vectors` - Motion vectors clip produced by Analyse (or a previous
//   Recalculate). These vectors will be refined and used as predictors.
//
// * `thsad` - SAD threshold for re-estimating bad quality vectors. Vectors with
//   SAD above this threshold will be re-estimated by search. Value should be
//   reduced (scaled) to block size 8x8. Default: 200.
//
// * `smooth` - Method for dividing coarse blocks to smaller blocks:
//   - 0: Use motion of the nearest block
//   - 1: Bilinear interpolation of 4 neighbors (default)
//
// * `blksize` - Horizontal block size in pixels for recalculation. Valid values:
//   4, 8, 16, 32. Default: 8.
//
// * `blksizev` - Vertical block size in pixels. Valid values: 4, 8, 16, 32.
//   Default: same as `blksize`.
//
// * `search` - Motion search algorithm (same values as Analyse):
//   - 0: OneTimeSearch - single step search, `searchparam` is the step size
//   - 1: NStepSearch - N-step search where N = `searchparam`
//   - 2: Logarithmic/Diamond search
//   - 3: Exhaustive search - slowest but finds best SAD match
//   - 4: Hexagon search (default) - good balance of speed and quality
//   - 5: UMH (Uneven Multi Hexagon) search - similar to x264
//   - 6: Horizontal exhaustive search
//   - 7: Vertical exhaustive search
//   Default: 4.
//
// * `searchparam` - Search parameter controlling radius or step size depending
//   on search algorithm. Default: 2.
//
// * `lambda` - Motion vector coherence penalty. Higher values produce smoother,
//   more coherent vector fields. Default depends on `truemotion`.
//
// * `chroma` - Whether to include chroma planes in SAD calculations (0/1).
//   Default: 1 (true).
//
// * `truemotion` - Preset mode as boolean (0/1). When true (1), optimizes for
//   coherent, physically plausible motion fields. When false (0), optimizes
//   purely for lowest SAD values. Default: 1 (true).
//
// * `pnew` - Relative penalty (scaled to 256) for accepting a new candidate
//   vector. A new vector must have `SAD + SAD * pnew / 256` lower than the
//   current best to be accepted. Default: 0 when truemotion=false, 50 when
//   truemotion=true.
//
// * `overlap` - Horizontal block overlap in pixels. Must be even and at most
//   half of `blksize`. Default: 0.
//
// * `overlapv` - Vertical block overlap in pixels. Must be even and at most
//   half of `blksizev`. Default: same as `overlap`.
//
// * `divide` - Post-processing block division mode:
//   - 0: No division
//   - 1: Divide each block into 4 subblocks, assign original vector to all
//   - 2: Divide blocks and assign median vectors to subblocks
//   Default: 0.
//
// * `meander` - Whether to alternate block scan direction in rows (0/1). When
//   true, scans left-to-right then right-to-left alternately, which can improve
//   motion field coherence. Default: 1 (true).
//
// * `fields` - Whether the input is field-based video (0/1). When true and
//   pel=2, automatically corrects motion vectors for vertical field shift.
//   Default: 0 (false).
//
// * `tff` - Top field first flag for field-based video (0/1). Only used when
//   `fields` is true. Indicates field order for proper motion vector correction.
//
// * `dct` - Block difference calculation mode:
//   - 0: SAD (Sum of Absolute Differences) - spatial domain
//   - 1-4: Various DCT-based metrics for handling brightness changes
//   - 5-10: SATD (Sum of Absolute Transformed Differences) variants
//   Default: 0.
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
//
// * `clip` - Alternative clip for analysis. Exists for compatibility with
//   original MVTools; this parameter was never used in the original plugin.
make_filter_function! {
    RecalculateFunction, "Recalculate"
    #[allow(unused_variables)]
    fn create_recalculate<'core>(
        _api: API,
        _core: CoreRef<'core>,
        super_clip: Node<'core>,
        vectors: Node<'core>,
        thsad: Option<i64>,
        smooth: Option<i64>,
        blksize: Option<i64>,
        blksizev: Option<i64>,
        search: Option<i64>,
        searchparam: Option<i64>,
        lambda: Option<i64>,
        chroma: Option<i64>,
        truemotion: Option<i64>,
        pnew: Option<i64>,
        overlap: Option<i64>,
        overlapv: Option<i64>,
        divide: Option<i64>,
        opt: Option<i64>,
        meander: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
        dct: Option<i64>,
        clip: Option<Node<'core>>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvrecalculate = Recalculate::new(
            super_clip,
            vectors,
            thsad,
            smooth,
            blksize,
            blksizev,
            search,
            searchparam,
            lambda,
            chroma,
            truemotion,
            pnew,
            overlap,
            overlapv,
            divide,
            meander,
            fields,
            tff,
            dct,
        )?;

        Ok(Some(Box::new(mvrecalculate)))
    }
}

// # Super
//
// Prepares a hierarchical multi-level "super" clip from source video for use by
// motion estimation and compensation functions.
//
// The super clip contains multiple scaled-down versions of the input video,
// forming a pyramid structure. This enables hierarchical motion search, where
// motion is first estimated at coarse scales and then refined at finer scales.
// The super clip also includes padding and optional subpixel interpolation.
//
// # Arguments
//
// * `clip` - Source video clip to process.
//
// * `hpad` - Horizontal padding in pixels added to each side of frames.
//   Padding allows motion estimation to work properly at frame borders where
//   blocks would otherwise extend outside the frame. Default: 8.
//
// * `vpad` - Vertical padding in pixels added to top and bottom of frames.
//   Default: 8.
//
// * `pel` - Subpixel motion estimation precision:
//   - 1: Full pixel precision only
//   - 2: Half-pixel precision (default)
//   - 4: Quarter-pixel precision
//   Higher precision gives more accurate motion vectors but requires more
//   memory and computation. Default: 2.
//
// * `levels` - Number of hierarchical pyramid levels to create. Each level is
//   half the resolution of the previous. 0 means automatically use all possible
//   levels based on block size. Default: 0.
//
// * `chroma` - Whether to process chroma (color) planes (0/1). When false, only
//   the luma plane is included in the super clip. Default: 1 (true).
//
// * `sharp` - Subpixel interpolation method for pel > 1:
//   - 0: Bilinear (soft, fast)
//   - 1: Bicubic (sharper)
//   - 2: Wiener (sharpest, default)
//   Default: 2.
//
// * `rfilter` - Hierarchical reduction (downscaling) filter:
//   - 0: Simple averaging (fastest)
//   - 1: Triangle filter
//   - 2: Bilinear filter (default)
//   - 3: Quadratic filter
//   - 4: Cubic filter (smoothest)
//   Higher values produce progressively smoother downscaled levels. Default: 2.
//
// * `pelclip` - Optional externally upsampled clip to use instead of internal
//   interpolation when pel > 1. Allows using custom upscaling algorithms like
//   nnedi3. The pelclip must be pel times the resolution of the source clip.
//   Default: None (use internal interpolation).
//
// * `opt` - Optimization level. Exists for compatibility with original MVTools;
//   this parameter is not used in zoomvtools.
make_filter_function! {
    SuperFunction, "Super"
    #[allow(unused_variables)]
    fn create_super<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        hpad: Option<i64>,
        vpad: Option<i64>,
        pel: Option<i64>,
        levels: Option<i64>,
        chroma: Option<i64>,
        sharp: Option<i64>,
        rfilter: Option<i64>,
        pelclip: Option<Node<'core>>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvsuper = Super::new(clip, hpad, vpad, pel, levels, chroma, sharp, rfilter, pelclip)?;

        Ok(Some(Box::new(mvsuper)))
    }
}

export_vapoursynth_plugin! {
    Metadata {
        identifier: PLUGIN_IDENTIFIER,
        namespace: "zoomv",
        name: "ZooMVTools",
        read_only: true,
    },
    [
        AnalyseFunction::new(),
        CompensateFunction::new(),
        Degrain1Function::new(),
        Degrain2Function::new(),
        Degrain3Function::new(),
        Degrain4Function::new(),
        Degrain5Function::new(),
        Degrain6Function::new(),
        FinestFunction::new(),
        MaskFunction::new(),
        RecalculateFunction::new(),
        SuperFunction::new()
    ]
}
