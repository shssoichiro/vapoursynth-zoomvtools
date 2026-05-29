mod fps_common;
mod mv_analyse;
mod mv_block_fps;
mod mv_compensate;
mod mv_degrain;
#[cfg(feature = "bench")]
pub mod mv_finest;
#[cfg(not(feature = "bench"))]
mod mv_finest;
mod mv_flow;
mod mv_flow_blur;
mod mv_flow_fps;
mod mv_flow_inter;
#[cfg(feature = "bench")]
pub mod mv_flow_interpolation;
#[cfg(not(feature = "bench"))]
mod mv_flow_interpolation;
mod mv_flow_shared;
mod mv_mask;
mod mv_recalculate;
mod mv_sc_detection;
mod mv_super;
mod validation_common;

pub use mv_analyse::Analyse;
pub use mv_block_fps::BlockFPS;
pub use mv_compensate::Compensate;
pub use mv_degrain::Degrain;
pub use mv_finest::Finest;
pub use mv_flow::Flow;
pub use mv_flow_blur::FlowBlur;
pub use mv_flow_fps::FlowFPS;
pub use mv_flow_inter::FlowInter;
pub use mv_mask::Mask;
pub use mv_recalculate::Recalculate;
pub use mv_sc_detection::SCDetection;
pub use mv_super::Super;
pub use zoomvtools::MVAnalysisData;

pub(crate) const MV_DEFAULT_SCD1: u64 = zoomvtools::MV_DEFAULT_SCD1;
pub(crate) const MV_DEFAULT_SCD2: u64 = zoomvtools::MV_DEFAULT_SCD2;
