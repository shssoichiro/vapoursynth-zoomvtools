# PROJECT KNOWLEDGE BASE

**Generated:** 2026-05-26
**Commit:** 27b553e
**Branch:** main

## OVERVIEW

Rust Cargo workspace that ports VapourSynth MVTools from C to Rust while preserving C-facing behavior. The workspace splits into a host-neutral core crate (`crates/zoomvtools`) and a VapourSynth wrapper/plugin crate (`crates/vapoursynth-zoomvtools`) with E2E parity tests plus separate core microbenchmarks.

Core stack: Rust 2024, VapourSynth plugin API, cpudetect-backed runtime-selected SIMD (`avx2`/`avx512`), `rustdct` for runtime DCT, GitLab CI on Arch Linux, MSRV/Rust version 1.95.

## STRUCTURE

```text
vapoursynth-zoomvtools/
├── Cargo.toml                              # Workspace manifest only; no root crate
├── Justfile                                # Canonical install/test/coverage/bench recipes
├── crates/
│   ├── zoomvtools/
│   │   ├── Cargo.toml                      # Core crate features and DCT/parity-test deps
│   │   ├── AGENTS.md                       # Crate-level core boundaries
│   │   ├── benches/                        # Criterion microbenches behind `bench`
│   │   └── src/                            # Motion search, pyramid, SIMD, metadata
│   └── vapoursynth-zoomvtools/
│       ├── Cargo.toml                      # cdylib+rlib wrapper crate
│       ├── src/                            # Plugin registration, VS adapters, filters
│       └── tests/                          # Feature-gated E2E parity suite vs C MVTools
├── scripts/                                # Python benchmark/report utilities + tests
├── test_files/                             # Video inputs for wall-clock benchmarks/E2E helpers
└── vapoursynth-mvtools/                    # Git submodule: C reference implementation
```

## WHERE TO LOOK

| Task | Location | Notes |
| ---- | -------- | ----- |
| Add or adjust a VapourSynth filter | `crates/vapoursynth-zoomvtools/src/filters/`, `crates/vapoursynth-zoomvtools/src/lib.rs` | Keep registration in `src/lib.rs`; keep implementation in filter files |
| Change motion search behavior | `crates/zoomvtools/src/plane_of_blocks.rs`, `group_of_planes.rs`, `params.rs` | `plane_of_blocks.rs` is the main hotspot |
| Change vector metadata/property ABI | `crates/zoomvtools/src/analysis.rs`, wrapper property readers/writers in `crates/vapoursynth-zoomvtools/src/filters/` | Keep serialized layout compatible |
| Work on frame pyramid / subpel logic | `crates/zoomvtools/src/mv_{frame,gof,plane}.rs`, `reduce/`, `refine/` | Core owns all pyramid math |
| SIMD or dispatch changes | `crates/zoomvtools/src/{sad,satd,degrain,reduce,refine,util}/` | Dispatch is runtime-selected in core |
| Wrapper-side plane/frame adaptation | `crates/vapoursynth-zoomvtools/src/util.rs`, `src/util/plane.rs` | Use padded helpers only |
| E2E parity tests | `crates/vapoursynth-zoomvtools/tests/`, `tests/common/` | Tests compare installed Rust plugin against installed C plugin |
| Benchmarks | `crates/zoomvtools/benches/`, `scripts/benchmark.py`, `scripts/simd_compare.py` | Criterion microbenches live in the core crate; do not auto-run benchmarks in agent sessions |
| Release/CI behavior | `.gitlab-ci.yml`, `Justfile` | Tag pipelines build Linux `.so` and Windows `.zip` artifacts |

## CONVENTIONS

- Workspace root is not a crate. All Rust code lives under `crates/`.
- `crates/zoomvtools` must remain free of `vapoursynth` imports. It owns algorithm/data-path code, cpudetect-backed CPU gating, metadata serialization, and host-neutral frame abstractions.
- `crates/vapoursynth-zoomvtools` owns all VapourSynth-facing concerns: `Node`/`FrameRef` handling, filter constructors, frame properties, plugin export, tracing glue, and E2E/bench harnesses.
- Top-level Rust modules use flat `foo.rs` files (`util.rs`, `filters.rs`), not `foo/mod.rs`. Nested module families use subdirectories.
- Filter registration is centralized in `crates/vapoursynth-zoomvtools/src/lib.rs` via `make_filter_function!`; filter modules define behavior and constructors, not registration.
- Runtime SIMD dispatch belongs in core and is selected once at the boundary. Do not recheck CPU features inside hot loops.
- Every `unsafe` block requires a `// SAFETY:` comment.
- E2E/plugin-loaded validation depends on installing the shared library into VapourSynth's plugin directory; plain rebuilds are not enough.

## PERFORMANCE

Filters are low-level functions that often perform intensive mathematical operations. They need to be as performant as possible. Follow these patterns in order to maximize their performance:

- Perform validation ONCE at the top level of the filter.
- Corollary to this, avoid Results, unwraps, checked arithmetic, etc. outside of the top-level validation. Use the following alternatives:
  - Arithmetic: Use plain arithmetic, saturating arithmetic, or wrapping arithmetic as the situation requires. Plain arithmetic is checked in debug mode and unchecked in release mode. This provides safety while preserving performance in release builds.
  - Slice indexing: Use the `semisafe` crate, which provides `get`, `get_mut`, and `copy` helpers in the `semisafe::slice` module. These are checked in debug mode and unchecked in release mode.
  - Unwrap/Expect/`?`: Use the `semisafe` crate, which provides `semisafe::result::unwrap` and `semisafe::option::unwrap`. These are checked in debug mode and unchecked in release mode.
  - Clamp: Use the `semisafe` crate, which provides `semisafe::cmp::clamp` to avoid a `const_assert!`, which invokes a performance penalty when the inputs are non-const.
- Fused multiply-add: Prefer using fused multiplay-add in hot functions over separate multiply-and-add operators. Use the `safefma` crate for floating-point FMA operations. This uses the `mul_add` function on FMA-enabled platforms, and falls back to separate multiply and add operations on non-FMA-enabled platforms to avoid a syscall to libm.
- `div_ceil`: The `div_ceil` standard library function safely handles negative and extreme values. However, it has considerably worse performance than the manual `(x + n - 1) / n` pattern, because it cannot be vectorized effectively. For locations where we are working with unsigned integers and a known non-zero divisor, prefer using the manual pattern.

## ANTI-PATTERNS (THIS PROJECT)

| Pattern | Status | Replacement |
| ------- | ------ | ----------- |
| `Frame::plane()` / `Frame::plane_mut()` | DENIED | `plane_with_padding()` / `plane_with_padding_mut()` |
| `LinkedList` | DENIED | `VecDeque` |
| `slice::get_unchecked` / `_mut` | DENIED | `get_dbg`, `get_dbg_mut`, `semisafe_get*` |
| Direct indexing in hot code | WARN | `semisafe_get()` / `semisafe_get_mut()` |
| `parameterized` inside `paste!` | FORBIDDEN | `for` loops over const arrays |
| Rechecking CPU features inside pixel/block loops | FORBIDDEN | Preselect function pointers once |
| `--no-default-features` for production installs | DISCOURAGED | Default SIMD builds, or explicit release install recipes |
| Importing `vapoursynth` into `crates/zoomvtools` | FORBIDDEN | Keep the core crate host-neutral |

## UNIQUE STYLES

- `verify_asm!` validates scalar vs SIMD equivalence across kernel families.
- SIMD-heavy modules commonly use `rust.rs` + `avx2.rs` + optional `avx512.rs`, with runtime gating plus shared generated tests.
- Test suites use `pastey::paste!` and per-module generator macros instead of repetitive handwritten backend tests.
- Bench fixtures use deterministic `Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes")`.
- E2E tests generate VapourSynth Python scripts and compare `core.mv.*` against `core.zoomv.*` output.
- Wrapper filter constructors preserve C-compatible argument shapes, including compatibility-only parameters like `opt`.
- ALL unit tests belong in a `tests.rs` submodule, not in the same file as the code under test.

## COMMANDS

```bash
# Install debug plugin for plugin-loaded tests
just install-debug

# Core/unit tests
cargo test --workspace

# E2E parity tests (preferred wrapper recipe)
just e2e

# Full local verification used by this repo
just precommit

# Coverage
just coverage
just coverage-e2e

# Build benchmarks only (CI-style)
just bench-build
```

## FEATURE FLAGS

- `avx2` / `avx512` — core SIMD backends; `avx512` implies `avx2`
- `bench` — exposes internals for Criterion benches
- `e2e` — wrapper integration tests against installed C MVTools
- `system_fftw` — deprecated compatibility feature; currently a no-op
- `tracing` — Perfetto tracing hooks
- `experimental` — testing-only features not ready for production

`static_simd` remains as a deprecated compatibility feature in the wrapper crate; runtime detection is automatic via cpudetect.

## NOTES

- `just install-debug` is required before rerunning E2E tests after non-test code changes because VapourSynth loads the installed plugin, not the fresh build artifact in `target/`.
- `just precommit` requires `sudo` because it runs `just e2e`, which copies the plugin into the system VapourSynth plugin directory.
- Local optimized install recipes (`install`, `install-relwithdebug`, `install-tracing`) deliberately use `--no-default-features --features avx512`.
- CI validates `fmt`, several clippy feature matrices, tests/clippy for test targets, coverage upload preparation, and `cargo bench --features bench --no-run`.
- Coverage flows that need installed-plugin tests should use `cargo llvm-cov clean`, source `cargo llvm-cov show-env --sh`, run normal `cargo build`/`cargo test`, then generate output with `cargo llvm-cov report`; do not run `cargo llvm-cov test` after sourcing `show-env`.
- Tag pipelines currently build one Linux release `.so` and one Windows cross-compiled `.zip`; older notes about extra `znver3` release variants are stale.
- `vapoursynth-mvtools/` is reference source only. Editing the submodule does nothing for tests unless the C plugin is separately built and installed.
- C MVTools parity caveats still matter: `Mask` is effectively 8-bit-only in E2E, `FlowInter` strict scene-change fallback assertions should stay 8-bit-only, and `FlowBlur` scheduling must match C `MVFlowBlur.c` behavior.
