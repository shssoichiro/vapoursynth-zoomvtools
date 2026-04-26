#[cfg(feature = "tracing")]
use std::sync::{Mutex, OnceLock};
#[cfg(feature = "tracing")]
use std::{env, fs::File};

#[cfg(feature = "tracing")]
use tracing::Dispatch;
#[cfg(feature = "tracing")]
use tracing_perfetto::PerfettoLayer;
#[cfg(feature = "tracing")]
use tracing_subscriber::{Registry, layer::SubscriberExt};

#[cfg(feature = "tracing")]
const PERFETTO_TRACE_ENV: &str = "ZOOMV_PERFETTO_TRACE";

#[cfg(feature = "tracing")]
static TRACE_DISPATCH: OnceLock<Option<Dispatch>> = OnceLock::new();

#[cfg(feature = "tracing")]
fn init_dispatch() -> Option<Dispatch> {
    let path = env::var_os(PERFETTO_TRACE_ENV)?;
    if path.is_empty() {
        return None;
    }

    let file = File::create(path).ok()?;
    let layer = PerfettoLayer::new(Mutex::new(file));
    Some(Dispatch::new(Registry::default().with(layer)))
}

#[cfg(feature = "tracing")]
fn get_dispatch() -> Option<&'static Dispatch> {
    TRACE_DISPATCH.get_or_init(init_dispatch).as_ref()
}

#[cfg(feature = "coz")]
const ANALYSE_FRAME: &str = "zoomv.analyse.frame";
#[cfg(feature = "coz")]
const RECALCULATE_FRAME: &str = "zoomv.recalculate.frame";
#[cfg(feature = "coz")]
const SEARCH_MVS_PLANE_DONE: &str = "zoomv.plane_of_blocks.search_mvs.plane_done";
#[cfg(feature = "coz")]
const RECALCULATE_MVS_PLANE_DONE: &str = "zoomv.plane_of_blocks.recalculate_mvs.plane_done";

#[cfg(feature = "coz")]
static ANALYSE_FRAME_PROGRESS: coz::Counter = coz::Counter::progress(ANALYSE_FRAME);
#[cfg(feature = "coz")]
static RECALCULATE_FRAME_PROGRESS: coz::Counter = coz::Counter::progress(RECALCULATE_FRAME);
#[cfg(feature = "coz")]
static SEARCH_MVS_PLANE_DONE_PROGRESS: coz::Counter = coz::Counter::progress(SEARCH_MVS_PLANE_DONE);
#[cfg(feature = "coz")]
static RECALCULATE_MVS_PLANE_DONE_PROGRESS: coz::Counter =
    coz::Counter::progress(RECALCULATE_MVS_PLANE_DONE);

#[cfg(feature = "coz")]
static ANALYSE_FRAME_BEGIN: coz::Counter = coz::Counter::begin(ANALYSE_FRAME);
#[cfg(feature = "coz")]
static ANALYSE_FRAME_END: coz::Counter = coz::Counter::end(ANALYSE_FRAME);
#[cfg(feature = "coz")]
static RECALCULATE_FRAME_BEGIN: coz::Counter = coz::Counter::begin(RECALCULATE_FRAME);
#[cfg(feature = "coz")]
static RECALCULATE_FRAME_END: coz::Counter = coz::Counter::end(RECALCULATE_FRAME);

#[cfg(feature = "coz")]
fn progress_counter(name: &'static str) -> &'static coz::Counter {
    match name {
        ANALYSE_FRAME => &ANALYSE_FRAME_PROGRESS,
        RECALCULATE_FRAME => &RECALCULATE_FRAME_PROGRESS,
        SEARCH_MVS_PLANE_DONE => &SEARCH_MVS_PLANE_DONE_PROGRESS,
        RECALCULATE_MVS_PLANE_DONE => &RECALCULATE_MVS_PLANE_DONE_PROGRESS,
        _ => panic!("unsupported Coz progress marker: {name}"),
    }
}

#[cfg(feature = "coz")]
fn latency_counters(name: &'static str) -> (&'static coz::Counter, &'static coz::Counter) {
    match name {
        ANALYSE_FRAME => (&ANALYSE_FRAME_BEGIN, &ANALYSE_FRAME_END),
        RECALCULATE_FRAME => (&RECALCULATE_FRAME_BEGIN, &RECALCULATE_FRAME_END),
        _ => panic!("unsupported Coz latency marker: {name}"),
    }
}

#[cfg(feature = "coz")]
#[inline]
pub(crate) fn progress(name: &'static str) {
    progress_counter(name).increment();
}

#[cfg(not(feature = "coz"))]
#[inline]
#[allow(clippy::missing_const_for_fn, reason = "match feature=coz variant")]
pub(crate) fn progress(_name: &'static str) {}

#[cfg(feature = "coz")]
pub(crate) struct LatencyGuard {
    end: &'static coz::Counter,
}

#[cfg(feature = "coz")]
impl LatencyGuard {
    #[inline]
    pub(crate) fn new(name: &'static str) -> Self {
        let (begin, end) = latency_counters(name);
        begin.increment();
        Self { end }
    }
}

#[cfg(feature = "coz")]
impl Drop for LatencyGuard {
    fn drop(&mut self) {
        self.end.increment();
    }
}

#[cfg(not(feature = "coz"))]
pub(crate) struct LatencyGuard;

#[cfg(not(feature = "coz"))]
impl LatencyGuard {
    #[inline(always)]
    #[allow(clippy::missing_const_for_fn, reason = "match feature=coz variant")]
    pub(crate) fn new(_name: &'static str) -> Self {
        Self
    }
}

#[inline(always)]
pub(crate) fn with_trace<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(feature = "tracing")]
    {
        // RATIONALE: This crate is loaded as a VapourSynth plugin (`cdylib`) and may
        // coexist with host/application subscribers. Scoped dispatch avoids taking
        // ownership of process-global tracing state.
        if let Some(dispatch) = get_dispatch() {
            return tracing::dispatcher::with_default(dispatch, f);
        }
    }

    f()
}
