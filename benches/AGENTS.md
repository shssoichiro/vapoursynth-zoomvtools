# BENCHMARKS KNOWLEDGE BASE

**Generated:** 2026-04-17

## OVERVIEW

Criterion performance benchmarks for SIMD kernels and utility functions. All gated behind `bench` feature, `harness = false`.

## STRUCTURE

```
benches/
├── average.rs    # Average kernel benchmarks
├── pad.rs        # Padding operation benchmarks
├── reduce.rs     # Downsampling filter benchmarks
├── resize.rs     # Resize operation benchmarks
├── refine.rs     # Sub-pixel interpolation benchmarks
├── util.rs       # Utility function benchmarks
├── luma.rs       # Luma sum benchmarks
├── limit.rs      # Limit operation benchmarks
├── overlaps.rs   # Overlap handling benchmarks
├── dct.rs        # DctHelper conversion benchmarks
├── sad.rs        # SAD kernel benchmarks
├── satd.rs       # SATD kernel benchmarks
└── degrain.rs    # Degrain benchmarks
```

Plus Python hyperfine scripts at `scripts/benchmark.py` for wall-clock comparison vs C MVTools.

## WHERE TO LOOK

| Benchmark | File | Notes |
|-----------|------|-------|
| DCT | `dct.rs` | `DctHelper::pixels_to_float_src` / `float_src_to_pixels`, u8/u16, 4x4 to 128x128, 8/10/16 bpp |
| SAD/SATD | `sad.rs`, `satd.rs` | u8/u16, multiple block sizes (4x4 to 32x32) |
| Degrain | `degrain.rs` | Generic `<RADIUS>`, see degrain benchmark gotchas in root AGENTS.md |
| Reduce/Refine | `reduce.rs`, `refine.rs` | Pyramid and sub-pixel performance |
| Hyperfine | `scripts/benchmark.py` | Rust vs C wall-clock, 8 filters, multiple configs |

## CONVENTIONS

- All 12 benches use `harness = false` with explicit `criterion_group!` / `criterion_main!`.
- Deterministic seed: `Xoshiro128StarStar::from_seed(*b"deadbeeflolcakes")`.
- Benchmarks test both `u8` and `u16` pixel types across multiple block sizes.
- Uses `std::hint::black_box()` for inputs to prevent optimization.
- Run via `just bench` (`cargo bench --features bench`).
- Build-only: `just bench-build` (`cargo bench --features bench --no-run`).

## HYPERFINE SCRIPTS

`scripts/benchmark.py` tests: `super`, `finest`, `analyse`, `recalculate`, `compensate`, `mask`, `degrain1`, `degrain3`.
Each filter has named configs: `default`, `blk4`, `search_umh`, `dct_satd`, etc.
Requires test video at `test_files/flower_8bit.mkv` and `test_files/flower_10bit.mkv`.
Uses `vspipe -o 0` (C) and `-o 1` (Rust) from same generated script.

## ANTI-PATTERNS

- Non-deterministic seeds (breaks benchmark reproducibility).
- Missing `black_box()` on inputs (compiler optimizes away work).
- Degrain weights causing overflow in `T::from(sum >> 8)` (see root AGENTS.md gotchas).
- Running hyperfine without test video files present.
