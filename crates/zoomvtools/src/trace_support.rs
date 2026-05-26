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
pub fn progress(name: &'static str) {
    progress_counter(name).increment();
}

#[cfg(not(feature = "coz"))]
#[inline]
#[allow(clippy::missing_const_for_fn, reason = "match feature=coz variant")]
pub fn progress(_name: &'static str) {}

#[cfg(feature = "coz")]
pub struct LatencyGuard {
    end: &'static coz::Counter,
}

#[cfg(feature = "coz")]
impl LatencyGuard {
    #[inline]
    #[must_use]
    pub fn new(name: &'static str) -> Self {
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
pub struct LatencyGuard;

#[cfg(not(feature = "coz"))]
impl LatencyGuard {
    #[inline(always)]
    #[allow(clippy::missing_const_for_fn, reason = "match feature=coz variant")]
    #[must_use]
    pub fn new(_name: &'static str) -> Self {
        Self
    }
}
