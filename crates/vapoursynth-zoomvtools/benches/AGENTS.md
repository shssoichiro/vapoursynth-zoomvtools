# BENCHMARKS KNOWLEDGE BASE

**Generated:** 2026-05-26

## OVERVIEW

Criterion microbench suites live here; wall-clock helpers live in `scripts/`.
There are 23 bench files. Every suite is declared explicitly in `crates/vapoursynth-zoomvtools/Cargo.toml` as `[[bench]]` with `harness = false` and `required-features = ["bench"]`.
This file is the source of truth for bench-local suite names and helper-script coverage.

## STRUCTURE

```text
benches/
├── Kernels/util: average.rs bitblt.rs dct.rs limit.rs luma.rs merge_planes.rs pad.rs resize.rs to_pixels.rs
├── Matching/interp: flow_interpolation.rs overlaps.rs sad.rs satd.rs
├── Filtering: degrain.rs
├── Reduce: reduce_average.rs reduce_bilinear.rs reduce_cubic.rs reduce_quadratic.rs reduce_triangle.rs
└── Refine: refine_bicubic.rs refine_bilinear.rs refine_ext.rs refine_wiener.rs
```

## WHERE TO LOOK

- `Cargo.toml`: add/remove/rename bench suites here and in `benches/`; no auto-discovery.
- `degrain.rs`: radius-generic microbench; exercises `select_degrain` for `R=1` and `R=3` across square size sweeps.
- `flow_interpolation.rs`: wrapper-side flow interpolation helpers; padded plane fixtures plus synthetic vector/mask inputs.
- `dct.rs`, `to_pixels.rs`, `merge_planes.rs`, `bitblt.rs`, `pad.rs`, `resize.rs`: frame/plane utility hot paths.
- `sad.rs`, `satd.rs`, `overlaps.rs`, `luma.rs`, `average.rs`, `limit.rs`: block metrics, overlap math, simple pixel kernels.
- `reduce_*`: one file per reduction kernel variant; keep variant naming aligned with `Cargo.toml` bench names.
- `refine_*`: one file per interpolation family; `refine_ext.rs` covers external subpel path, others cover filter families.

## CONVENTIONS

- Deterministic fixtures use `Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes")`.
- Inputs to timed code go through `std::hint::black_box()`.
- Most suites benchmark both `u8` and `u16`, with explicit size/block sweeps rather than parameterized macro generation.
- Every suite owns its own `criterion_group!` / `criterion_main!`; there is no shared aggregator bench.
- Some benches call wrapper crate helpers, not just `zoomvtools` core symbols. Check imports before moving code across crates.

## HYPERFINE SCRIPTS

- `scripts/benchmark.py` covers `super`, `finest`, `analyse`, `recalculate`, `compensate`, `mask`, `flow`, `flowblur`, `flowinter`, `flowfps`, `blockfps`, `scdetection`, `degrain1`, `degrain3`.
- It generates paired C/Rust VapourSynth scripts, then compares `vspipe -o 0` vs `vspipe -o 1` from the same script body.
- Source inputs: `test_files/flower_8bit.mkv`, `test_files/flower_10bit.mkv`; helper auto-generates adjacent `.y4m` via `ffmpeg` if missing.
- `scripts/simd_compare.py` runs `cargo bench` across CPU/feature matrices, writes temporary repo-local `.cargo/config.toml`, may re-exec under `systemd-inhibit`, and emits self-contained HTML (`simd_compare.html` by default).

## ANTI-PATTERNS

- Adding a new `benches/*.rs` file without the matching `[[bench]]` entry in `Cargo.toml`.
- Renaming a suite without keeping file name, bench name, and `--bench <suite>` usage aligned.
- Non-deterministic RNG seeds or missing `black_box()` around timed inputs.
- Assuming `benchmark.py` still covers only the older subset; flow/flowblur/flowinter/flowfps/blockfps/scdetection are included.
- Running `simd_compare.py` while depending on a hand-maintained repo-local `.cargo/config.toml`; the script overwrites that path temporarily.
