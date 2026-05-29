# FILTERS KNOWLEDGE BASE

**Generated:** 2026-04-17

## OVERVIEW

VapourSynth filter implementations for MVTools pipeline entrypoints. Owns Super/Analyse/Compensate/Recalculate/Degrain/Mask runtime behavior and frame-property contracts.

## STRUCTURE

```
src/filters/
├── mv_super.rs / mv_super/       # Super: multi-resolution pyramid producer
├── mv_analyse.rs / mv_analyse/   # Analyse: motion vector estimation + vector clip output
├── mv_compensate.rs              # Compensate: motion compensation from vectors
├── mv_recalculate.rs             # Recalculate: vector refinement on existing vectors
├── mv_degrain.rs                 # Degrain: temporal denoising (generic RADIUS)
├── mv_mask.rs                    # Mask: motion vector visualization
├── mv_flow.rs                    # Flow: optical flow compensation
├── mv_flow_blur.rs               # FlowBlur: motion-blurred optical flow
├── mv_flow_inter.rs              # FlowInter: flow-based frame interpolation
├── mv_flow_fps.rs                # FlowFPS: optical flow FPS conversion
├── mv_block_fps.rs               # BlockFPS: block-based FPS conversion
├── mv_finest.rs                  # Finest: finest pyramid level extraction
├── mv_flow_interpolation.rs      # Shared flow interpolation helpers
├── mv_flow_shared.rs             # Shared flow filter utilities
├── mv_sc_detection.rs            # Scene change detection
├── fps_common.rs                 # Shared FPS filter validation
├── validation_common.rs          # Shared filter validation utilities
└── filters.rs                    # Re-exports all filters
```

## WHERE TO LOOK

| Filter | File | Primary role |
|--------|------|--------------|
| Super | `mv_super.rs` | Multi-resolution pyramid creation |
| Analyse | `mv_analyse.rs` | Motion vector estimation |
| Compensate | `mv_compensate.rs` | Motion compensation |
| Recalculate | `mv_recalculate.rs` | Vector refinement |
| Degrain1-6 | `mv_degrain.rs` | Temporal denoising (generic `<RADIUS>`) |
| Mask | `mv_mask.rs` | Motion vector visualization |
| Flow | `mv_flow.rs` | Optical flow compensation |
| FlowBlur | `mv_flow_blur.rs` | Motion-blurred optical flow |
| FlowInter | `mv_flow_inter.rs` | Flow-based frame interpolation |
| FlowFPS | `mv_flow_fps.rs` | Optical flow FPS conversion |
| BlockFPS | `mv_block_fps.rs` | Block-based FPS conversion |
| Finest | `mv_finest.rs` | Finest pyramid level extraction |
| DepanEstimate | `mv_super.rs` | Motion estimation (merges C Stage1/2/3) |

## CONVENTIONS (FILTERS-ONLY)

- Filter structs parameterized by `'core`, store `Node<'core>` handles.
- Every filter implements `Filter<'core>`: `video_info`, `get_frame_initial`, `get_frame`.
- VapourSynth registration via `make_filter_function!` in `src/lib.rs`; keep constructor signatures aligned.
- Constructor arg parsing: optional VS params as `Option<i64>`/`Option<f64>`/`Option<Node<'core>>`, defaults via `map_or(...)`, boolean flags via `is_none_or(...)`/`is_some_and(...)`, enum conversion via `TryFrom<i64>`.
- Super-clip metadata: frame 0 properties (`Super_height`, `Super_hpad`, `Super_vpad`, `Super_pel`, `Super_modeyuv`, `Super_levels`). Consumers must validate before processing.
- Vector-clip metadata: `MVTools_MVAnalysisData` (serialized `MVAnalysisData`) + `MVTools_vectors` (packed block vectors). Producers: Analyse/Recalculate. Consumers: Compensate/Recalculate.
- Constructor-only metadata validation paths can rely on `MVTools_MVAnalysisData` alone; `MVTools_vectors` is only needed once runtime frame processing reads block vectors.
- `MVAnalysisData` serialization lives in `crates/zoomvtools/src/analysis.rs`: `bytes()` / `from_bytes()` for raw payloads, `scale_thscd()` for threshold scaling. VapourSynth clip/property reads stay in wrapper helper `mv_analyse::read_mv_analysis_data_from_vector_clip(...)`.
- Degrain uses generic `<RADIUS>` struct; Degrain1-6 are separate `make_filter_function!` registrations with different arg counts (`RADIUS * 2` mvbw/mvfw nodes).
- `DepanEstimate` merges C Stage1/Stage2/Stage3 into one filter. `get_frame(n)` computes per-frame motion for `{n-1, n, n+1}` so Stage-3 scene-change gating can compare neighbor trust values.
- `DepanEstimate show=True` draws only correlation for `k == n`. Secondary/right-window overlay is emitted only when `zoommax != 1.0`.
- `DepanEstimate` FFT execution is serialized via `Mutex<R2CPlan32>` / `Mutex<C2RPlan32>` on filter struct. Keep `// HAZARD(perf): ...` notes near lock sites; this is known fmParallel bottleneck.
- Flow filters (`mv_flow.rs`, `mv_flow_blur.rs`, `mv_flow_inter.rs`) share interpolation helpers in `mv_flow_interpolation.rs` and common utilities in `mv_flow_shared.rs`.
- FPS filters (`mv_block_fps.rs`, `mv_flow_fps.rs`) share validation logic in `fps_common.rs`. BlockFPS uses overlap windows and SAD-based masking.
- After the Analyse borrowed-view refactor, most remaining wrapper filters already read borrowed VapourSynth plane slices directly. The migration goal is to keep every algorithmic entrypoint in `crates/zoomvtools`, with the wrapper reduced to VapourSynth adaptation. `Super` now delegates pyramid construction to `zoomvtools::filters::super_filter`, keeping only VS clip validation, optional `pelclip` geometry checks, frame allocation, and first-frame prop writes. `BlockFPS` now delegates interpolation/rendering to `zoomvtools::filters::block_fps`, keeping only request scheduling, vector prop IO, exact-frame/fallback selection, output allocation, and duration props.
- FlowFPS follows C `MVFlowFPS.cpp` for output frame-count metadata (`num_frames = input_frames * fb / fa` with truncation), while BlockFPS uses the shared `1 + (input_frames - 1) * fb / fa` rule.
- `FlowBlur` frame scheduling: backward vectors from `mvbw` at `n - delta`, forward from `mvfw` at `n + delta`. Fallback to source when either direction unusable.
- `FlowInter` >8-bit scene-change caveat: C `core.mv.FlowInter` may differ from source for 10/16-bit clips with `blend=0` and low scene thresholds. Keep strict fallback assertions limited to 8-bit.
- Unit tests that invoke `core.zoomvtools.*` through `Environment::from_script` depend on plugin namespace availability in test runtime. If namespace is missing, keep coverage in `e2e` tests after `just install-debug`.

## ANTI-PATTERNS (FILTERS-ONLY)

- Reading super/vector props without validating property presence/type/size on frame 0.
- Emitting vector clips without both required properties (`MVTools_MVAnalysisData`, `MVTools_vectors`).
- Skipping geometry consistency checks between super clip, source clip, and vector metadata.
- Bypassing `scale_thscd(...)` when converting user thresholds to block/pixel-scaled thresholds.
- Diverging constructor default semantics from existing `Option + map_or` patterns across filters.
