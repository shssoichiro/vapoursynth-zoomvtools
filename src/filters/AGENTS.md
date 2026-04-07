# FILTERS KNOWLEDGE BASE

**Generated:** 2026-04-06

## OVERVIEW

VapourSynth filter implementations for the MVTools pipeline entrypoints.
Owns Super/Analyse/Compensate/Recalculate runtime behavior and frame-property contracts.

## STRUCTURE

```
src/filters/
├── mv_super.rs        # Super: multi-resolution pyramid producer
├── mv_analyse.rs      # Analyse: motion vector estimation + vector clip output
├── mv_compensate.rs   # Compensate: motion compensation from vectors
└── mv_recalculate.rs  # Recalculate: vector refinement/research on existing vectors
```

## WHERE TO LOOK

| Filter | File | Primary role |
|--------|------|--------------|
| Super | `src/filters/mv_super.rs` | Multi-resolution pyramid creation |
| Analyse | `src/filters/mv_analyse.rs` | Motion vector estimation |
| Compensate | `src/filters/mv_compensate.rs` | Motion compensation |
| Recalculate | `src/filters/mv_recalculate.rs` | Vector refinement |

## CONVENTIONS (FILTERS-ONLY)

- Filter structs are parameterized by `'core` and store `Node<'core>` handles.
- Every filter implements `Filter<'core>` with the same lifecycle surface:
  - `video_info`
  - `get_frame_initial`
  - `get_frame`
- VapourSynth registration uses `make_filter_function!` in `src/lib.rs`; keep constructor signatures aligned with registered arguments.
- Constructor arg parsing pattern:
  - optional VS params as `Option<i64>` / `Option<f64>` / `Option<Node<'core>>`
  - defaults via `map_or(...)`, boolean flags via `is_none_or(...)` / `is_some_and(...)`
  - enum conversion through `TryFrom<i64>`
- Super-clip metadata contract is frame properties on frame 0:
  - `Super_height`, `Super_hpad`, `Super_vpad`, `Super_pel`, `Super_modeyuv`, `Super_levels`
  - consumers (`Analyse`/`Compensate`/`Recalculate`) must parse and validate before processing
- Vector-clip metadata contract is frame properties:
  - `MVTools_MVAnalysisData` (`PROP_MVANALYSISDATA`) stores serialized `MVAnalysisData`
  - `MVTools_vectors` (`PROP_VECTORS`) stores packed block vectors
  - producers: `Analyse` and `Recalculate`; consumers: `Compensate` and `Recalculate`
- `MVAnalysisData` serialization/deserialization is the compatibility boundary:
  - write bytes with `MVAnalysisData::bytes()`
  - read with `MVAnalysisData::from_vector_clip(...)`
  - scale scene-change thresholds with `MVAnalysisData::scale_thscd(...)` in vector consumers

## ANTI-PATTERNS (FILTERS-ONLY)

- Reading super/vector props without validating property presence/type/size on frame 0.
- Emitting vector clips without both required properties (`MVTools_MVAnalysisData`, `MVTools_vectors`).
- Skipping geometry consistency checks between super clip, source clip, and vector metadata.
- Bypassing `scale_thscd(...)` when converting user thresholds to block/pixel-scaled thresholds.
- Diverging constructor default semantics from existing `Option + map_or` patterns across filters.
