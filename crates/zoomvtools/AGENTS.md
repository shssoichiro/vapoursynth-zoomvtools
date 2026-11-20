# ZOOMVTOOLS CORE KNOWLEDGE BASE

## OVERVIEW

Reusable core library crate for the motion-analysis and interpolation pipeline. This crate must remain free of `vapoursynth` dependencies; host integrations pass frame-plane slices, strides, and metadata in through the public API.

## STRUCTURE

```
crates/zoomvtools/
├── benches/              # Criterion microbenches for core kernels and host-neutral filters
├── src/lib.rs           # Core crate entry and re-exports
├── src/frame.rs         # Host-neutral frame-plane adapters
├── src/analysis.rs      # MVAnalysisData serialization and property keys
├── src/util.rs          # Pixel trait, cpudetect-backed CPU gates, math, mask/fps helpers
├── src/util/            # Core utility submodules and tests
├── src/reduce/          # Reduction kernels and tests
├── src/refine/          # Subpel refinement kernels and tests
└── src/...              # Core motion-analysis, SIMD, and helper modules
```

## CONVENTIONS

- No `vapoursynth` imports anywhere in this crate.
- Core algorithm modules live directly in this crate; the root plugin re-exports them instead of compiling duplicate sources.
- Stable public API items are reexported from `src/lib.rs`; implementation modules stay private or `pub(crate)` unless `feature = "bench"` needs temporary benchmark access.
- Public filter consumers should import from `zoomvtools::{Super, Analyse, MVAnalysisData, FrameView, ...}` rather than `zoomvtools::filters::*` or other internal modules.
- `frame::FramePlanes` and `frame::FramePlanesMut` are the boundary for host-owned pixel buffers.
- `analysis::MVAnalysisData` owns the serialized vector metadata format; wrapper crates handle clip/property IO.
- `Recalculate::new_with_visible_resolution` is opt-in for the same unscaled image at the same origin with different right/bottom block-grid padding; its caller must guarantee image identity because rounded extents cannot establish it.
- Analyse and Recalculate support spatial SAD with 16x2 blocks but reject every SATD mode for that shape; their preselected SATD pointer is a panic sentinel, not a SAD fallback.
- Root wrapper-only helpers such as `with_trace(...)` stay in the plugin crate.

## WHERE TO LOOK

| Task             | Location                                                                                               | Notes                           |
| ---------------- | ------------------------------------------------------------------------------------------------------ | ------------------------------- |
| Frame coupling   | `src/frame.rs`, `src/mv_frame.rs`, `src/mv_gof.rs`, `src/group_of_planes.rs`, `src/plane_of_blocks.rs` | Core frame seam                 |
| Metadata changes | `src/analysis.rs`                                                                                      | Keep byte layout compatible     |
| SIMD/kernel work | `src/{sad,satd,degrain,reduce,refine,...}`                                                             | Runtime dispatch stays in core via cpudetect |
| Core microbenches | `benches/`, `Cargo.toml`                                                                              | Criterion suites live here and build with `--features bench` |
| Core tests       | `cargo test -p zoomvtools`                                                                             | Includes crate-local unit tests |
