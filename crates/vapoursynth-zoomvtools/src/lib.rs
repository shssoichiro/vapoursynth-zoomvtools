#![allow(missing_docs)]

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
    BlockFPS, Compensate, Degrain, Finest, Flow, FlowBlur, FlowFPS, FlowInter, Mask, Recalculate,
    SCDetection,
};

#[macro_use]
#[cfg(test)]
mod tests;

mod filters;
mod trace_support;
pub mod util;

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
            &super_clip,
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
            api, core, clip, &super_clip, mvbw, mvfw, blur, prec, thscd1, thscd2,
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
