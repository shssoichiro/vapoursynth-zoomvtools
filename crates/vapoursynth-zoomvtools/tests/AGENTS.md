# E2E TESTS KNOWLEDGE BASE

**Generated:** 2026-04-17

## OVERVIEW

End-to-end tests comparing Rust zoomvtools vs C MVTools reference implementation. Feature-gated (`e2e`).

## STRUCTURE

```
tests/
├── e2e_super.rs        # Super filter comparison
├── e2e_analyse.rs      # Analyse filter comparison
├── e2e_recalculate.rs  # Recalculate filter comparison
├── e2e_compensate.rs   # Compensate filter comparison
├── e2e_degrain.rs      # Degrain filter comparison
├── e2e_mask.rs         # Mask filter comparison
├── e2e_finest.rs       # Finest filter comparison
├── e2e_flow.rs         # Flow filter comparison
├── e2e_flow_blur.rs    # FlowBlur filter comparison
└── common/
    ├── mod.rs          # Module root, require_mvtools! macro
    ├── comparison.rs   # assert_frames_match, compare_frames, compare_frame_properties
    ├── script_gen.rs   # TestClipConfig, FilterParams, generate_*_comparison_script helpers
    └── detection.rs    # check_mvtools_available
```

## WHERE TO LOOK

| Task | Location | Notes |
|------|----------|-------|
| Add e2e test | `e2e_*.rs` | Follow existing parameterized patterns |
| Test clip generation | `common/script_gen.rs` | Blank, Gradient, Checkerboard, MovingBox, Noise |
| Frame comparison | `common/comparison.rs` | Pixel-level tolerance, mean tolerance, max different pixels |
| C MVTools check | `common/detection.rs` | `require_mvtools!` guard macro |

## CONVENTIONS

- All e2e tests gated by `#![cfg(feature = "e2e")]`.
- Uses `parameterized` crate for format matrix: `YUV420P8`, `YUV420P10`, `YUV420P16`.
- Generates VapourSynth Python scripts applying BOTH C and Rust filters.
- Two outputs: `-o 0` = C, `-o 1` = Rust. Compared via `assert_frames_match<T>()`.
- `require_mvtools!()` panics early if C reference unavailable.
- **MUST run `just install-debug` before `cargo test --features e2e`** — tests load system-installed plugin.

## KNOWN CONSTRAINTS

- C MVTools `core.mv.Mask` rejects >8-bit clips. Mask e2e tests for P10/P16 may fail unless script normalizes.
- Test video files required at `test_files/flower_8bit.mkv` and `test_files/flower_10bit.mkv`.
- C MVTools `core.mv.BlockFPS` currently defaults `mode` to `3` when omitted (source-of-truth: `vapoursynth-mvtools/src/MVBlockFPS.c`), even though `USAGE.md` documents default `0`. Keep e2e default-param expectations aligned with C behavior.
- C MVTools `core.mv.FlowFPS` computes output `num_frames` as `input_frames * fb / fa` (truncating), while `core.mv.BlockFPS` uses `1 + (input_frames - 1) * fb / fa`. Keep FlowFPS and BlockFPS e2e expectations separate.

## ANTI-PATTERNS

- Running e2e tests without `just install-debug` first (stale plugin loaded).
- Assuming exact pixel match for floating-point operations (use tolerance).
- Adding mask tests for >8-bit formats without normalization.
