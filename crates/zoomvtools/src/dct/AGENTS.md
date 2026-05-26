# DCT KNOWLEDGE BASE

**Generated:** 2026-04-25

## OVERVIEW

DCT (Discrete Cosine Transform) via FFTW external crate. Used in motion search modes 3-4 for frequency-domain block matching.

## STRUCTURE

```
src/dct/
├── rust.rs    # Scalar float_src_to_pixels conversion
├── avx2.rs    # AVX2-accelerated float_src_to_pixels (95% faster on width >= 8)
├── tests.rs   # DCT tests with expected_ac/expected_dc mathematical verification
└── dct.rs     # Module root (not present - logic in src/dct.rs)
```

Module root: `src/dct.rs` (130 lines). Subdirectory contains only `rust.rs`, `avx2.rs`, `tests.rs`.

## WHERE TO LOOK

| Area | File | Notes |
|------|------|-------|
| DctHelper struct | `src/dct.rs` | Manages FFTW R2RPlan32, float buffers, pixel conversion |
| bytes_2d() | `src/dct.rs:64` | Full DCT pipeline: pixels→float→FFTW→pixels |
| pixels_to_float_src | `src/dct.rs:78` | Plane-to-float conversion (scalar only) |
| float_src_to_pixels | `src/dct.rs:94` | DCT coefficients back to pixels (has AVX2 path) |
| AVX2 conversion | `dct/avx2.rs` | 95% faster on width >= 8 |
| DCT tests | `dct/tests.rs` | Mathematical verification via expected_ac/expected_dc helpers |

## CONVENTIONS (DCT-SPECIFIC)

- External FFI dependency: `fftw` crate v0.8.0 with `R2RPlan32` (single-precision real-to-real transform).
- Transform kind: `R2RKind::FFTW_REDFT10` (DCT-II).
- Plan created once per block size in `DctHelper::new()`, reused across frames.
- `dct_shift` and `dct_shift0` control coefficient scaling based on block size (next power of 2 + 2).
- AVX2 accelerates only `float_src_to_pixels` (inverse transform output). Forward transform (`pixels_to_float_src`) remains scalar.
- Test verification uses mathematical DCT formula (`sqrt(2)/2` scaling, shift, clamp) rather than simple equality.
- Benchmarks cover 4x4 to 128x128 block sizes, 8/10/16 bpp.

## ANTI-PATTERNS

- Recreating `R2RPlan32` per frame (plan creation is expensive; cache in `DctHelper`).
- Assuming AVX2 covers full DCT pipeline (only inverse transform output is accelerated).
- Incorrect `dct_shift`/`dct_shift0` calculation (must match next power of 2 logic).
- Missing `Flag::ESTIMATE` in plan creation (causes FFTW measure phase overhead).
