# E2E TESTS KNOWLEDGE BASE

**Generated:** 2026-05-26

## OVERVIEW

Wrapper E2E tests. Feature-gated (`e2e`). Build VapourSynth scripts that compare installed C `core.mv.*` filters against installed Rust `core.zoomv.*`, then check frames and selected frame props.

## STRUCTURE

```text
tests/
├── e2e_super.rs                    # Super parity; includes blank-equivalent Gradient/Checkerboard coverage
├── e2e_analyse.rs                  # Analyse vector/property parity
├── e2e_recalculate.rs              # Recalculate parity
├── e2e_compensate.rs               # Compensate parity
├── e2e_degrain.rs                  # Degrain parity
├── e2e_mask.rs                     # Mask parity; effectively 8-bit-focused
├── e2e_finest.rs                   # Finest parity
├── e2e_flow.rs                     # Flow parity
├── e2e_flow_blur.rs                # FlowBlur parity
├── e2e_flow_fps.rs                 # FlowFPS parity + fps/frame-count/source-fallback probes
├── e2e_block_fps.rs                # BlockFPS parity + fps/frame-count/source-fallback probes
├── e2e_flow_inter.rs               # FlowInter parity + scene-change fallback checks
├── e2e_sc_detection.rs             # SCDetection behavioral parity
├── e2e_sc_detection_constructor.rs # SCDetection constructor/validation parity
└── common/
    ├── mod.rs                      # `require_mvtools!()` macro
    ├── comparison.rs               # Pixel/property comparison helpers
    ├── script_gen.rs               # Clip generators + `generate_*_comparison_script`
    └── detection.rs                # C MVTools presence check
```

## WHERE TO LOOK

| Task | Location | Notes |
|------|----------|-------|
| Add or extend filter parity | `e2e_*.rs` | Follow existing parameterized format matrices and first-frame property checks |
| Adjust generated VS scripts | `common/script_gen.rs` | Usually emits output `0`=C, `1`=Rust; some helpers also expose output `2`=source |
| Change pixel/property assertions | `common/comparison.rs` | `assert_frames_match` for pixels, `compare_frame_properties` for props |
| Update MVTools availability gate | `common/mod.rs`, `common/detection.rs` | Every E2E file calls `require_mvtools!()` |
| Debug FPS/frame-count mismatches | `e2e_flow_fps.rs`, `e2e_block_fps.rs` | Separate probe subprocesses; frame-count expectations differ by filter |
| Debug scene-change behavior | `e2e_flow_inter.rs`, `e2e_sc_detection*.rs` | Keep constructor validation separate from runtime behavior |

## CONVENTIONS

- Every E2E file is `#![cfg(feature = "e2e")]` and guards each test with `require_mvtools!()`.
- Tests instantiate scripts via `Environment::from_script(...)`; this loads installed plugins, not freshly built artifacts in `target/`.
- `common/script_gen.rs` compares `core.mv.*` against `core.zoomv.*`; output wiring is often `0`=C, `1`=Rust, sometimes `2`=source clip for fallback/reference checks.
- Most parity matrices cover `vs.YUV420P8`, `vs.YUV420P10`, `vs.YUV420P16`.
- Motion-sensitive tests typically use `ClipContentType::MovingBox`; first-frame property parity is commonly checked before deeper frame probes.

## KNOWN CONSTRAINTS

- After any non-test code change, reinstall first (`just install-debug`) before rerunning E2E; otherwise `Environment::from_script` will exercise a stale installed plugin.
- `ClipContentType::Gradient` and `ClipContentType::Checkerboard` currently emit blank clips. They do not create meaningful structure or motion.
- Only `ClipContentType::MovingBox` and seeded `ClipContentType::Noise` currently produce meaningful test content.
- `Mask` is effectively 8-bit-only in E2E. Keep strict assertions and new coverage aligned with C MVTools limits.
- `FlowInter` strict source-fallback assertions should stay 8-bit-only; for `>8`-bit, C output may differ from source while still matching Rust parity.
- `FlowFPS` and `BlockFPS` do not share frame-count math. `FlowFPS`: `input_frames * fb / fa`. `BlockFPS`: `1 + (input_frames - 1) * fb / fa`.

## ANTI-PATTERNS

- Rerunning E2E after wrapper/core changes without reinstalling the plugin first.
- Using `Gradient` or `Checkerboard` for motion-sensitive assertions.
- Assuming every generated script exposes only outputs `0` and `1`; probe helpers may require source at output `2`.
- Reusing `FlowFPS` expected frame counts for `BlockFPS`, or vice versa.
- Adding strict `Mask` or `FlowInter` fallback assertions for `>8`-bit paths.
