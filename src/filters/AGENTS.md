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

## CONVENTIONS (FILTERS-ONLY)

- Filter structs parameterized by `'core`, store `Node<'core>` handles.
- Every filter implements `Filter<'core>`: `video_info`, `get_frame_initial`, `get_frame`.
- VapourSynth registration via `make_filter_function!` in `src/lib.rs`; keep constructor signatures aligned.
- Constructor arg parsing: optional VS params as `Option<i64>`/`Option<f64>`/`Option<Node<'core>>`, defaults via `map_or(...)`, boolean flags via `is_none_or(...)`/`is_some_and(...)`, enum conversion via `TryFrom<i64>`.
- Super-clip metadata: frame 0 properties (`Super_height`, `Super_hpad`, `Super_vpad`, `Super_pel`, `Super_modeyuv`, `Super_levels`). Consumers must validate before processing.
- Vector-clip metadata: `MVTools_MVAnalysisData` (serialized `MVAnalysisData`) + `MVTools_vectors` (packed block vectors). Producers: Analyse/Recalculate. Consumers: Compensate/Recalculate.
- Constructor-only metadata validation paths can rely on `MVTools_MVAnalysisData` alone; `MVTools_vectors` is only needed once runtime frame processing reads block vectors.
- `MVAnalysisData` serialization: `bytes()` for write, `from_vector_clip()` for read, `scale_thscd()` for threshold scaling.
- Degrain uses generic `<RADIUS>` struct; Degrain1-6 are separate `make_filter_function!` registrations with different arg counts (`RADIUS * 2` mvbw/mvfw nodes).
- `DepanEstimate` merges C Stage1/Stage2/Stage3 into one filter. `get_frame(n)` computes per-frame motion for `{n-1, n, n+1}` so Stage-3 scene-change gating can compare neighbor trust values.
- `DepanEstimate` FFT execution is serialized via `Mutex<R2CPlan32>` / `Mutex<C2RPlan32>` on filter struct. Keep `// HAZARD(perf): ...` notes near lock sites; this is known fmParallel bottleneck.
- `DepanEstimate show=True` draws only correlation for `k == n`. Secondary/right-window overlay is emitted only when `zoommax != 1.0`.
- Unit tests that invoke `core.zoomvtools.*` through `Environment::from_script` depend on plugin namespace availability in test runtime. If namespace is missing, keep coverage in `e2e` tests after `just install-debug`.

## ANTI-PATTERNS (FILTERS-ONLY)

- Reading super/vector props without validating property presence/type/size on frame 0.
- Emitting vector clips without both required properties (`MVTools_MVAnalysisData`, `MVTools_vectors`).
- Skipping geometry consistency checks between super clip, source clip, and vector metadata.
- Bypassing `scale_thscd(...)` when converting user thresholds to block/pixel-scaled thresholds.
- Diverging constructor default semantics from existing `Option + map_or` patterns across filters.
