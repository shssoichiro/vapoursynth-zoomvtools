// Performance
#![warn(clippy::clear_with_drain)]
#![warn(clippy::format_collect)]
#![warn(clippy::format_push_string)]
#![warn(clippy::imprecise_flops)]
#![warn(clippy::inefficient_to_string)]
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
#![warn(clippy::must_use_candidate)]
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

use crate::filters::{
    BlockFPS, Compensate, Degrain, DepanAnalyse, DepanCompensate, DepanEstimate, DepanStabilise,
    Finest, Flow, FlowBlur, FlowFPS, FlowInter, Mask, Recalculate, SCDetection,
};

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

make_filter_function! {
    BlockFPSFunction, "BlockFPS"
    fn create_block_fps<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mode: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvblockfps = BlockFPS::new(
            clip,
            super_clip,
            mvbw,
            mvfw,
            num,
            den,
            mode,
            ml,
            blend,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvblockfps)))
    }
}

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

make_filter_function! {
    DepanAnalyseFunction, "DepanAnalyse"
    fn create_depan_analyse<'core>(
        _api: API,
        _core: CoreRef<'core>,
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
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdepananalyse = DepanAnalyse::new(
            clip, vectors, mask, zoom, rot, pixaspect, error, info, wrong, zerow, thscd1, thscd2,
            fields, tff,
        )?;

        Ok(Some(Box::new(mvdepananalyse)))
    }
}

make_filter_function! {
    DepanEstimateFunction, "DepanEstimate"
    fn create_depan_estimate<'core>(
        _api: API,
        _core: CoreRef<'core>,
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
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdepanestimate = DepanEstimate::new(
            clip, trust, winx, winy, wleft, wtop, dxmax, dymax, zoommax, stab, pixaspect, info,
            show, fields, tff,
        )?;

        Ok(Some(Box::new(mvdepanestimate)))
    }
}

make_filter_function! {
    DepanCompensateFunction, "DepanCompensate"
    fn create_depan_compensate<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        data: Node<'core>,
        offset: Option<f64>,
        subpixel: Option<i64>,
        pixaspect: Option<f64>,
        matchfields: Option<i64>,
        mirror: Option<i64>,
        blur: Option<i64>,
        info: Option<i64>,
        fields: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdepancompensate = DepanCompensate::new(
            clip,
            data,
            offset,
            subpixel,
            pixaspect,
            matchfields,
            mirror,
            blur,
            info,
            fields,
            tff,
        )?;

        Ok(Some(Box::new(mvdepancompensate)))
    }
}

make_filter_function! {
    DepanStabiliseFunction, "DepanStabilise"
    fn create_depan_stabilise<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        data: Node<'core>,
        cutoff: Option<f64>,
        damping: Option<f64>,
        initzoom: Option<f64>,
        addzoom: Option<i64>,
        prev: Option<i64>,
        next: Option<i64>,
        mirror: Option<i64>,
        blur: Option<i64>,
        dxmax: Option<f64>,
        dymax: Option<f64>,
        zoommax: Option<f64>,
        rotmax: Option<f64>,
        subpixel: Option<i64>,
        pixaspect: Option<f64>,
        fitlast: Option<i64>,
        tzoom: Option<f64>,
        info: Option<i64>,
        method: Option<i64>,
        fields: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvdepanstabilise = DepanStabilise::new(
            clip,
            data,
            cutoff,
            damping,
            initzoom,
            addzoom,
            prev,
            next,
            mirror,
            blur,
            dxmax,
            dymax,
            zoommax,
            rotmax,
            subpixel,
            pixaspect,
            fitlast,
            tzoom,
            info,
            method,
            fields,
        )?;

        Ok(Some(Box::new(mvdepanstabilise)))
    }
}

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

make_filter_function! {
    FlowFunction, "Flow"
    fn create_flow<'core>(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        vectors: Node<'core>,
        time: Option<f64>,
        mode: Option<i64>,
        fields: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
        tff: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvflow = Flow::new(
            api,
            core,
            clip,
            super_clip,
            vectors,
            time,
            mode,
            fields,
            thscd1,
            thscd2,
            tff,
        )?;

        Ok(Some(Box::new(mvflow)))
    }
}

make_filter_function! {
    FlowBlurFunction, "FlowBlur"
    fn create_flow_blur<'core>(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        blur: Option<f64>,
        prec: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvflowblur = FlowBlur::new(
            api, core, clip, super_clip, mvbw, mvfw, blur, prec, thscd1, thscd2,
        )?;

        Ok(Some(Box::new(mvflowblur)))
    }
}

make_filter_function! {
    FlowInterFunction, "FlowInter"
    fn create_flow_inter<'core>(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        time: Option<f64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvflowinter =
            FlowInter::new(api, core, clip, &super_clip, mvbw, mvfw, time, ml, blend, thscd1, thscd2)?;

        Ok(Some(Box::new(mvflowinter)))
    }
}

make_filter_function! {
    FlowFPSFunction, "FlowFPS"
    fn create_flow_fps<'core>(
        api: API,
        core: CoreRef<'core>,
        clip: Node<'core>,
        super_clip: Node<'core>,
        mvbw: Node<'core>,
        mvfw: Node<'core>,
        num: Option<i64>,
        den: Option<i64>,
        mask: Option<i64>,
        ml: Option<f64>,
        blend: Option<i64>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
        opt: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvflowfps = FlowFPS::new(
            api,
            core,
            clip,
            &super_clip,
            mvbw,
            mvfw,
            num,
            den,
            mask,
            ml,
            blend,
            thscd1,
            thscd2,
        )?;

        Ok(Some(Box::new(mvflowfps)))
    }
}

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

make_filter_function! {
    SCDetectionFunction, "SCDetection"
    fn create_sc_detection<'core>(
        _api: API,
        _core: CoreRef<'core>,
        clip: Node<'core>,
        vectors: Node<'core>,
        thscd1: Option<i64>,
        thscd2: Option<i64>,
    ) -> Result<Option<Box<dyn Filter<'core> + 'core>>, Error> {
        let mvscdetection = SCDetection::new(clip, vectors, thscd1, thscd2)?;

        Ok(Some(Box::new(mvscdetection)))
    }
}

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
        BlockFPSFunction::new(),
        CompensateFunction::new(),
        Degrain1Function::new(),
        Degrain2Function::new(),
        Degrain3Function::new(),
        Degrain4Function::new(),
        Degrain5Function::new(),
        Degrain6Function::new(),
        DepanAnalyseFunction::new(),
        DepanEstimateFunction::new(),
        DepanCompensateFunction::new(),
        DepanStabiliseFunction::new(),
        FinestFunction::new(),
        FlowFunction::new(),
        FlowBlurFunction::new(),
        FlowInterFunction::new(),
        FlowFPSFunction::new(),
        MaskFunction::new(),
        RecalculateFunction::new(),
        SCDetectionFunction::new(),
        SuperFunction::new(),
    ]
}
