# WRAPPER CRATE KNOWLEDGE BASE

## OVERVIEW

- `vapoursynth-zoomvtools` builds both `cdylib` and `rlib`.
- `cdylib` is the plugin artifact loaded by VapourSynth; `rlib` exists for in-crate tests.
- This crate owns the VapourSynth boundary only: plugin export, filter registration, VS node/frame/property adaptation, wrapper-side tracing hooks, and E2E harnesses.
- Core algorithm/data-path ownership stays in `crates/zoomvtools`, including Criterion microbench coverage.

## STRUCTURE

```text
crates/vapoursynth-zoomvtools/
├── Cargo.toml          # cdylib/rlib crate, feature forwarding
├── src/lib.rs          # plugin metadata, `make_filter_function!`, `export_vapoursynth_plugin!`
├── src/filters.rs      # re-exports filter modules
├── src/filters/        # filter implementations; see local AGENTS
├── src/util.rs         # wrapper-side frame/plane adapters; see local AGENTS for subdir details
├── src/util/           # VapourSynth plane helpers
├── src/trace_support.rs# tracing feature glue for plugin/runtime boundaries
├── src/tests.rs        # shared in-crate test helpers and `verify_asm!`
└── tests/              # feature-gated installed-plugin parity tests; see local AGENTS
```

## WHERE TO LOOK

| Task | Location | Notes |
| ---- | -------- | ----- |
| Register or rename a plugin filter | `src/lib.rs` | Keep exported name, constructor signature, and plugin metadata aligned |
| Change wrapper constructor wiring | `src/lib.rs` + matching file in `src/filters/` | Macro signature is the public VS boundary; filter module owns behavior |
| Change wrapper-side frame/property adaptation | `src/util.rs`, `src/util/` | Stay on the VapourSynth side; do not move reusable logic into wrapper by default |
| Change plugin export/tracing setup | `src/lib.rs`, `src/trace_support.rs` | Wrapper-only concern |
| Add unit-style wrapper tests | `src/tests.rs` or filter-local `tests.rs` | For installed namespace/parity, use `tests/` instead |
| Add E2E parity coverage | `tests/` | Installed Rust plugin vs installed C MVTools |
| Add or adjust Criterion coverage | `../zoomvtools/benches/`, `../zoomvtools/Cargo.toml` | Core microbenches live in the core crate |

## CONVENTIONS

- Keep all `make_filter_function!` registrations and the single `export_vapoursynth_plugin!` block in `src/lib.rs`; do not scatter registration into filter modules.
- `src/filters.rs` is the re-export boundary for wrapper filters only; keep it private to the crate.
- Feature shape is intentional: `default`, `avx2`, `avx512`, and `experimental` forward to `zoomvtools`; `system_fftw` remains as deprecated compatibility ballast but is currently a no-op; `tracing` forwards plus enables wrapper tracing deps; `bench` forwards plus unlocks bench-only visibility; `e2e` gates integration tests only; `static_simd` is deprecated compatibility ballast.
- Constructor signatures in `src/lib.rs` must preserve VapourSynth/C-facing argument shapes, including compatibility-only params such as `opt`.
- If a filter constructor signature changes, update `src/lib.rs`, the filter module `new(...)`, and any affected E2E script generation/tests together.
- `src/tests.rs` is for shared helper code and SIMD-vs-scalar assertions inside this crate. Passing those tests does not prove the installed plugin path works.
- Wrapper E2E depends on the installed shared library, not the fresh `target/` build artifact. Reinstall before rerunning parity tests after non-test code changes.
- Criterion microbenches live in `crates/zoomvtools/benches/` because they exercise core kernels and host-neutral filter code.
- This wrapper crate owns VapourSynth adaptation and installed-plugin E2E tests, not reusable algorithm benchmarks.
- Defer sub-area detail to local guides: `src/filters/AGENTS.md`, `src/util/AGENTS.md`, `tests/AGENTS.md`.

## ANTI-PATTERNS

- Registering filters inside `src/filters/*` instead of `src/lib.rs`.
- Moving reusable algorithmic code from `crates/zoomvtools` into wrapper-only modules because a filter needs it once.
- Exposing wrapper internals publicly outside the existing `bench` gating.
- Treating `e2e` as a forwarded core feature; in this crate it is a local test gate.
- Rebuilding and immediately running parity tests without reinstalling the plugin.
