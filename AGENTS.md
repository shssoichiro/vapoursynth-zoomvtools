# PROJECT KNOWLEDGE BASE

**Generated:** 2026-04-06
**Commit:** 7b15c4a
**Branch:** main

## OVERVIEW

VapourSynth motion vector estimation plugin. Rust rewrite of MVTools for video super-resolution and motion analysis. Core stack: Rust, VapourSynth API, AVX2 SIMD.

## STRUCTURE

```
vapoursynth-zoomvtools/
├── src/
│   ├── lib.rs              # Plugin entry, filter exports
│   ├── filters/            # VapourSynth filters (Super, Analyse, Compensate, Recalculate)
│   ├── util/               # SIMD utilities, Pixel trait, performance code
│   ├── reduce/             # Downsampling filters (5 algorithms)
│   ├── refine/             # Sub-pixel interpolation (3 algorithms)
│   ├── plane_of_blocks.rs  # Core motion search (3200+ lines)
│   └── ...
├── benches/                # Criterion benchmarks
├── tests/                  # E2E tests (feature-gated)
└── scripts/                # Python benchmark scripts
```

## WHERE TO LOOK

| Task              | Location                                        | Notes                                  |
| ----------------- | ----------------------------------------------- | -------------------------------------- |
| Add filter        | `src/filters/`, `src/lib.rs`                    | Follow existing macro patterns         |
| Motion algorithms | `src/plane_of_blocks.rs`                        | Search patterns, predictors, DCT modes |
| SIMD optimization | `src/util/`, `src/sad/`, `src/satd/`            | rust.rs + avx2.rs pattern              |
| Multi-resolution  | `src/mv_plane.rs`, `src/reduce/`, `src/refine/` | Pyramid levels, sub-pixel              |
| Test patterns     | `src/tests.rs`                                  | `verify_asm!` macro                    |

## CODE MAP

| Symbol            | Type   | File                        | Role                                  |
| ----------------- | ------ | --------------------------- | ------------------------------------- |
| `PlaneOfBlocks`   | struct | `src/plane_of_blocks.rs`    | Core motion search engine             |
| `Super`           | filter | `src/filters/mv_super.rs`   | Multi-resolution pyramid creation     |
| `Analyse`         | filter | `src/filters/mv_analyse.rs` | Motion vector estimation              |
| `MVGroupOfFrames` | struct | `src/mv_gof.rs`             | Temporal frame management             |
| `Pixel`           | trait  | `src/util.rs`               | Generic u8/u16 pixel abstraction      |
| `SearchType`      | enum   | `src/params.rs`             | Algorithm selection (Hex2, UMH, etc.) |

## CONVENTIONS (DEVIATIONS FROM STANDARD RUST)

**Module Structure:** Uses `mod_module_files` - top-level modules stay as `src/util.rs`, NOT `src/util/mod.rs`. Nested modules (e.g., `reduce/average/`) DO use subdirectories.

**SIMD Pattern:** Every performance module follows `rust.rs` + `avx2.rs` structure. Runtime dispatch via `cfg_if!` checking `crate::util::has_avx2()`.

**Bench Feature Gate:** Modules declared twice in `lib.rs` - `pub` under `bench` feature, `mod` otherwise. Exposes internals for Criterion benchmarks.

**Debug-Checked Indexing:** Use `get_dbg()`/`get_dbg_mut()` from `src/util.rs` instead of indexing or `get_unchecked`. Bounds-checked in debug, unchecked in release.

**Test Structure:** Unit tests in `#[cfg(test)] mod tests` in separate files (e.g., `src/pad/tests.rs`). Integration tests use `#[macro_use] mod tests` in `src/tests.rs`.

## ANTI-PATTERNS (FORBIDDEN)

| Pattern                         | Status      | Replacement                       |
| ------------------------------- | ----------- | --------------------------------- |
| `Frame::plane()`                | DENIED      | `plane_with_padding()`            |
| `Frame::plane_mut()`            | DENIED      | `plane_with_padding_mut()`        |
| `LinkedList`                    | DENIED      | `VecDeque`                        |
| Direct indexing `arr[i]`        | WARN        | `get_dbg(arr, i)`                 |
| `parameterized` inside `paste!` | FORBIDDEN   | Use `for` loops over const arrays |
| `no_simd` in production         | DISCOURAGED | Testing only                      |

## COMMANDS

```bash
# Install (required after any code change before e2e tests)
just install-debug

# Run tests
cargo test
just install-debug && cargo test --features e2e

# Pre-commit (fmt, clippy, e2e, bench-build)
just precommit

# Coverage
just coverage

# Benchmarks
just bench
python scripts/benchmark.py super
```

## FEATURE FLAGS

- `bench` - Expose internals for Criterion benchmarks
- `e2e` - End-to-end tests vs C MVTools
- `no_simd` - Disable SIMD (testing only)
- `static_simd` - Compile-time SIMD selection
- `tracing` - Perfetto trace support

## NOTES

**IMPORTANT** **E2E Test Requirement:** You MUST run `just install-debug` before rerunning `cargo test` if you changed non-test code, or else the changes will not be picked up. E2E tests load the system-installed plugin.

**Safety Comments:** All `unsafe` blocks require `// SAFETY:` explaining why safe. SIMD is the primary unsafe usage.

**Clippy:** Extensive lint config at top of `lib.rs`. See `clippy.toml` for disallowed methods.

**C Plugin:** The code for the C plugin we are porting from is located in a submodule at `./vapoursynth-mvtools`. This can be used for reference.

**Mask E2E Format Constraint:** C MVTools `core.mv.Mask` currently rejects >8-bit clips (`YUV420P10`/`YUV420P16`). Keep this in mind when adding mask e2e coverage: tests parameterized by higher bit depths may fail before reaching Rust-side behavior unless the script normalizes mask inputs.

**Degrain Benchmark Gotchas:** `select_degrain::<T, RADIUS>(w, h)` requires `RADIUS * 2` refs, `RADIUS * 2` stride entries, and `RADIUS * 2` weights. Strides are byte-based (`width * size_of::<T>()`). In `src/degrain/rust.rs`, output conversion uses `T::from(sum >> 8).expect("fits in T")`, so benchmark weights must avoid overflow (safe baseline: `w_src = 256`, all ref weights `0`).
