# OVERVIEW

- `scripts/` is a small Python utility area, not library code.
- Primary roles: wall-clock Rust-vs-C harness (`benchmark.py`), SIMD/CPU matrix report generator (`simd_compare.py`), focused CLI/cleanup tests.
- Audience: agents editing script behavior, CLI flags, subprocess flow, report output, or cleanup semantics.
- Keep changes local to script workflows; do not move repo-wide policy here.
- Do not tell users or agents to run benchmarks automatically from routine verification.

# WHERE TO LOOK

- `benchmark.py`: wall-clock comparison harness. Builds temporary VapourSynth scripts, runs `poop` with two `vspipe` outputs, compares `core.mv.*` vs `core.zoomv.*`.
- `benchmark.py` `SOURCE_FILES`: canonical flower inputs. Accepts MKV sources, auto-materializes sibling `.y4m` files with `ffmpeg` when missing.
- `benchmark.py` `FILTERS`: per-filter parameter matrices and script generator selection.
- `simd_compare.py`: Criterion microbench matrix runner. Executes `cargo bench --no-default-features` with per-run feature sets and target CPUs.
- `simd_compare.py` `RUNS`: authoritative label/CPU/feature matrix. `--no512` removes the AVX-512 run and report column.
- `simd_compare.py` `write_cargo_config()` / `remove_cargo_config()`: temporary `.cargo/config.toml` lifecycle.
- `simd_compare.py` `render_html()`: single-file HTML report writer; default output `simd_compare.html` at repo root.
- `test_benchmark.py`: asserts Y4M conversion behavior and generated-script source-path handling.
- `test_simd_compare.py`: asserts CLI matrix selection and report contents; treat cleanup guarantees as part of contract.

# CONVENTIONS

- Prefer small helper functions around subprocess/file lifecycle; tests are straightforward `unittest`, not pytest-style fixtures.
- Preserve current CLI shapes unless intentionally changing user-facing behavior.
- Keep script-generated VapourSynth snippets explicit; C and Rust paths are usually built side by side for parity timing.
- In `benchmark.py`, preserve the existing source normalization flow: resolve MKV path, reuse existing `.y4m`, convert only when needed.
- In `simd_compare.py`, treat `.cargo/config.toml` as temporary state owned by the script; remove it in all exit paths.
- Preserve Linux sleep-inhibition behavior unless deliberately changing it: re-exec through `systemd-inhibit`, skip on non-Linux, `--skip-inhibit`, or inherited inhibit env.
- Output paths in `simd_compare.py` are resolved relative to repo root when not absolute; keep that behavior documented in code/tests if changed.
- When editing subprocess behavior, update tests for both success path and cleanup/error path.

# ANTI-PATTERNS

- Do not add automatic benchmark execution to general test/verification flows.
- Do not leave temporary `.vpy` files or `.cargo/config.toml` behind after failures or interrupts.
- Do not bypass existing cleanup tests when changing file-handling logic.
- Do not hardcode new benchmark inputs outside `SOURCE_FILES` without updating the script contract.
- Do not silently change run labels, feature strings, or HTML column names in `RUNS`; tests and report consumers rely on them.
- Do not replace side-by-side Rust/C benchmark construction with shared objects when plugin-specific behavior must stay isolated.
