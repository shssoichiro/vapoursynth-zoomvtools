pub use zoomvtools::trace_support::LatencyGuard;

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
