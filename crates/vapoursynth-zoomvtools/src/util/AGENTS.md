# VAPOURSYNTH UTIL KNOWLEDGE BASE

**Generated:** 2026-04-17

## OVERVIEW

VapourSynth-specific adapter helpers that stay in the root plugin crate. Core math, dispatch, and pixel abstractions now live in `crates/zoomvtools/src/util.rs` and its submodules.

## STRUCTURE

```
src/util/
└── plane.rs             # VapourSynth plane access helpers
```

## WHERE TO LOOK

| Task | Location | Notes |
| ---- | -------- | ----- |
| Read padded planes | `plane.rs` | Wrapper-side access to VapourSynth plane buffers |
| Build frame-plane views | `../util.rs` | `frame_view_from_vs()` is the preferred plain-input seam; it pairs borrowed planes with per-plane pitch in `zoomvtools::frame::FrameView` |
| Root pixel bound | `../util.rs` | Extends core `Pixel` with VapourSynth `Component` |

## CONVENTIONS

- Keep VapourSynth-specific logic here and keep reusable algorithms in `crates/zoomvtools`.
- Root `src/util.rs` may re-export core helpers, but it should not regain ownership of core implementation files.
- Plane access must continue to use `plane_with_padding()` / `plane_with_padding_mut()` rather than direct VapourSynth plane APIs.
- For plain clip inputs, prefer `frame_view_from_vs()` over separate `frame_planes(...)` plus manual stride reconstruction; keep owned-frame adapters for synthesized/owned paths only.

## ANTI-PATTERNS

- Moving reusable utility code back under root `src/util/`.
- Importing `vapoursynth` into `crates/zoomvtools`.
- Using direct `Frame::plane()` / `Frame::plane_mut()` access instead of the padded helpers.
