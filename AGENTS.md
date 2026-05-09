# PROJECT KNOWLEDGE BASE

**Generated:** 2026-04-25
**Commit:** f49d73e
**Branch:** main

## OVERVIEW

VapourSynth motion vector estimation plugin. Rust rewrite of MVTools for video super-resolution and motion analysis. Core stack: Rust, VapourSynth API, AVX2 SIMD. Edition 2024, MSRV 1.95.

## STRUCTURE

```
vapoursynth-zoomvtools/
├── src/
│   ├── lib.rs              # Plugin entry, filter exports, clippy config (123 lines)
│   ├── filters/            # VapourSynth filters (Super, Analyse, Compensate, Recalculate, Degrain1-6, Mask, Flow, FlowBlur, FlowInter, BlockFPS, FlowFPS, Finest, DepanEstimate)
│   ├── util/               # SIMD utilities, Pixel trait, BlockFunctions dispatch, CPU gating
│   ├── reduce/             # Downsampling filters (5 algorithms: average, triangle, bilinear, quadratic, cubic)
│   ├── refine/             # Sub-pixel interpolation (3 algorithms: bilinear, bicubic, wiener)
│   ├── sad/                # Sum of Absolute Differences kernels
│   ├── satd/               # Sum of Absolute Transformed Differences kernels
│   ├── degrain/            # Temporal denoising implementations
│   ├── dct/                # DCT via FFTW (R2RPlan32, DctHelper)
│   ├── overlaps/           # Overlap windowing (cosine-squared, 9-window variants)
│   ├── resize/             # Vector-field resizer (SimpleResize, table-driven)
│   ├── luma/               # Luma sum kernels
│   ├── limit/              # Vector limit clamping
│   ├── pad/                # Frame padding
│   ├── average/            # 2-pixel averaging
│   ├── fake/               # Test doubles (mirrors plane_of_blocks, group_of_planes, block_data)
│   ├── plane_of_blocks.rs  # Core motion search engine (3200+ lines)
│   └── ...
├── benches/                # Criterion benchmarks (20 files, harness=false)
├── tests/                  # E2E tests vs C MVTools (feature-gated)
├── scripts/                # Python hyperfine benchmark scripts
└── vapoursynth-mvtools/    # Submodule: C reference implementation
```

## WHERE TO LOOK

| Task              | Location                                        | Notes                                           |
| ----------------- | ----------------------------------------------- | ----------------------------------------------- |
| Add filter        | `src/filters/`, `src/lib.rs`                    | Follow `make_filter_function!` macro patterns   |
| Motion algorithms | `src/plane_of_blocks.rs`                        | Search patterns, predictors, DCT modes          |
| SIMD optimization | `src/{sad,satd,degrain,reduce,refine}/`         | `rust.rs` + `avx2.rs` pattern, runtime dispatch |
| Multi-resolution  | `src/mv_plane.rs`, `src/reduce/`, `src/refine/` | Pyramid levels, sub-pixel                       |
| FPS filters       | `src/filters/mv_block_fps.rs`, `mv_flow_fps.rs` | Frame rate conversion with motion interpolation |
| Flow filters      | `src/filters/mv_flow{,_blur,_inter}.rs`         | Optical flow-based operations                   |
| DCT search        | `src/dct/`, `src/plane_of_blocks.rs`            | FFTW-based DCT, modes 3-4                       |
| Overlap handling  | `src/overlaps/`, `src/filters/mv_block_fps.rs`  | 9-window cosine-squared system                  |
| Test patterns     | `src/tests.rs`                                  | `verify_asm!` macro for SIMD correctness        |
| E2E tests         | `tests/e2e_*.rs`, `tests/common/`               | Script generation, frame comparison             |
| Benchmarks        | `benches/*.rs`, `scripts/benchmark.py`          | Criterion + hyperfine, deterministic seed       |

## CODE MAP

| Symbol            | Type   | File                          | Role                                   |
| ----------------- | ------ | ----------------------------- | -------------------------------------- |
| `PlaneOfBlocks`   | struct | `src/plane_of_blocks.rs`      | Core motion search engine              |
| `Super`           | filter | `src/filters/mv_super.rs`     | Multi-resolution pyramid creation      |
| `Analyse`         | filter | `src/filters/mv_analyse.rs`   | Motion vector estimation               |
| `MVGroupOfFrames` | struct | `src/mv_gof.rs`               | Temporal frame management              |
| `Pixel`           | trait  | `src/util.rs`                 | Generic u8/u16 pixel abstraction       |
| `SearchType`      | enum   | `src/params.rs`               | Algorithm selection (Hex2, UMH, etc.)  |
| `BlockFunctions`  | struct | `src/util/block_functions.rs` | Per-block function pointer dispatch    |
| `MVAnalysisData`  | struct | `src/filters/mv_analyse.rs`   | Serialized vector clip metadata        |
| `DctHelper`       | struct | `src/dct.rs`                  | FFTW-based DCT via R2RPlan32           |
| `OverlapWindows`  | struct | `src/overlaps.rs`             | 9-window cosine-squared overlap system |
| `SimpleResize`    | struct | `src/resize.rs`               | Table-driven vector-field resizer      |

## CONVENTIONS (DEVIATIONS FROM STANDARD RUST)

**Module Structure:** Uses `mod_module_files` - top-level modules stay as `src/util.rs`, NOT `src/util/mod.rs`. Nested modules (e.g., `reduce/average/`) DO use subdirectories. Enforced by `#![warn(clippy::mod_module_files)]`.

**SIMD Pattern:** Every performance module follows `rust.rs` + `avx2.rs` structure. Runtime dispatch via `#[cfg]` and checking `crate::util::has_avx2()`. No build.rs - dispatch is runtime, not compile-time (unless `static_simd` feature).

**Vector-field resize path:** `SimpleResize::resize()` is for `Pixel` component types (`u8`/`u16`). Signed motion vectors (`i16`) use `SimpleResize::resize_i16()` to preserve C-compatible vector clamping without relying on VapourSynth `Component` trait bounds.

**Bench Feature Gate:** Modules declared twice in `lib.rs` - `pub mod` under `bench` feature, `mod` otherwise. Exposes internals for Criterion benchmarks. Applied to ~20 modules uniformly.

**Debug-Checked Indexing:** Use `semisafe_get()`/`semisafe_get_mut()` from `src/util.rs` instead of indexing or `get_unchecked`. Bounds-checked in debug, unchecked in release. Enforced by clippy lint.

**Test Structure:** Unit tests in `#[cfg(test)] mod tests` in separate files (e.g., `src/pad/tests.rs`). Integration tests use `#[macro_use] mod tests` in `src/tests.rs`. Test generator macros per module (`get_sad_tests!`, `degrain_tests!`, etc.).

**Filter Registration:** All filter registration via `make_filter_function!` macro in `lib.rs`, not in filter modules. Filter modules define struct + `new()` constructor; VapourSynth parameter parsing is centralized.

**Crate Type:** Dual `cdylib` + `rlib` - shared library for VapourSynth loading, rlib for benchmarks/tests.

## ANTI-PATTERNS (FORBIDDEN)

| Pattern                               | Status      | Replacement                       |
| ------------------------------------- | ----------- | --------------------------------- |
| `Frame::plane()`                      | DENIED      | `plane_with_padding()`            |
| `Frame::plane_mut()`                  | DENIED      | `plane_with_padding_mut()`        |
| `LinkedList`                          | DENIED      | `VecDeque`                        |
| Direct indexing `arr[i]`              | WARN        | `semisafe_get(arr, i)`            |
| `parameterized` inside `paste!`       | FORBIDDEN   | Use `for` loops over const arrays |
| `--no-default-features` in production | DISCOURAGED | Testing only                      |
| `slice::get_unchecked`                | DENIED      | `get_dbg`                         |
| `slice::get_unchecked_mut`            | DENIED      | `get_dbg_mut`                     |

## UNIQUE STYLES

- **`verify_asm!` macro:** Single macro validates Rust vs SIMD equivalence across all performance modules (two arms: return-value vs mutable-dest)
- **Test generator macros:** Each kernel module defines a macro generating tests for both rust and avx2 backends (`get_sad_tests!`, `degrain_tests!`, etc.)
- **`pastey::paste!` for test names:** Dynamic test function names incorporating module identifier (uses `pastey` crate, not `paste`)
- **`should_run()` runtime SIMD gate:** Tests skip at runtime if CPU lacks required flags, not just compile-time `#[cfg]`
- **Deterministic benchmark seeds:** Fixed seed `*b"deadbeeflolcakes"` across all benchmarks
- **E2E script generation:** Python VapourSynth scripts generated from Rust structs for C vs Rust comparison
- **Extensive clippy config:** 123 lines of lint directives at top of `lib.rs`
- **SAFETY comments:** Predominantly non-zero guarantees, SIMD dispatch safety, plane initialization

## COMMANDS

```bash
# Install (required after any code change before e2e tests)
just install-debug

# Run tests
cargo test
just install-debug && cargo test --features e2e

# Pre-commit (fmt, clippy, clippy --tests, e2e, bench-build)
just precommit

# Coverage
just coverage
just coverage-e2e

# Benchmarks
just bench
python scripts/benchmark.py super
```

## FEATURE FLAGS

- `bench` - Expose internals for Criterion benchmarks
- `e2e` - End-to-end tests vs C MVTools
- `avx2` - Compile AVX2 backends (default)
- `avx512` - Compile AVX-512 backends and imply `avx2` (default)
- `static_simd` - Compile-time SIMD selection
- `tracing` - Perfetto trace support

`--no-default-features` disables all SIMD backends and is only intended for testing.

## NOTES

**IMPORTANT** **E2E Test Requirement:** You MUST run `just install-debug` before rerunning `cargo test` if you changed non-test code, or else the changes will not be picked up. E2E tests load the system-installed plugin.

**Safety Comments:** All `unsafe` blocks require `// SAFETY:` explaining why safe. SIMD is the primary unsafe usage. Enforced by `clippy::undocumented_unsafe_blocks`.

**Clippy:** Extensive lint config at top of `lib.rs`. See `clippy.toml` for disallowed methods. Notable: `linkedlist` denied, `indexing_slicing` warned, `unwrap_used` warned.

**C Plugin:** The code for the C plugin we are porting from is located in a submodule at `./vapoursynth-mvtools`. This can be used for reference.

**Mask E2E Format Constraint:** C MVTools `core.mv.Mask` currently rejects >8-bit clips (`YUV420P10`/`YUV420P16`). Keep this in mind when adding mask e2e coverage: tests parameterized by higher bit depths may fail before reaching Rust-side behavior unless the script normalizes mask inputs.

**Degrain Benchmark Gotchas:** `select_degrain::<T, RADIUS>(w, h)` requires `RADIUS * 2` refs, `RADIUS * 2` stride entries, and `RADIUS * 2` weights. Strides are byte-based (`width * size_of::<T>()`). In `src/degrain/rust.rs`, output conversion uses `T::from(sum >> 8).expect("fits in T")`, so benchmark weights must avoid overflow (safe baseline: `w_src = 256`, all ref weights `0`).

**Precommit requires sudo:** `just precommit` runs `just e2e` which calls `just install-debug`, using `sudo cp` to install the plugin to `/usr/lib/vapoursynth/`.

**`opt` parameter:** The C plugin has an `opt` parameter to its functions. The Rust plugin does not use this, instead automatically choosing the best available implementation based on auto-detected CPU flags, and allowing scalar-only builds via `--no-default-features`. It exists in the Rust `src/lib.rs` only for compatibility reasons.

**FlowBlur parity behavior:** `FlowBlur` frame scheduling must request backward vectors from `mvbw` at `n - delta` and forward vectors from `mvfw` at `n + delta`, and only when both offsets stay in range. Runtime fallback must return source frame when either direction is unusable (scene change) or ref offsets are out of range, matching C `MVFlowBlur.c`.

**FlowInter >8-bit scene-change test caveat:** In synthetic scene-change scripts with `blend=0` and very low scene thresholds, C `core.mv.FlowInter` may differ from source for 10/16-bit clips (while still matching Rust parity). Keep strict `src == flowinter` fallback assertions limited to 8-bit unless test setup is revised.

**GitLab tag releases:** `.gitlab-ci.yml` tag pipelines build Linux and Windows release libraries in generic and `znver3` variants on Linux runners. Windows artifacts are cross-compiled with `x86_64-pc-windows-gnu` using `mingw-w64-gcc`, then uploaded to GitLab Generic Package Registry and attached to the GitLab release for the tag.
