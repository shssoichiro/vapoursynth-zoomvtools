# REFINEMENT KNOWLEDGE BASE

**Generated:** 2026-04-06

## OVERVIEW

Sub-pixel interpolation filters used during motion search refinement.
Provides half-pixel and quarter-pixel samples for motion estimation precision.

## STRUCTURE

```
src/refine/
├── bicubic/   # 4-tap Catmull-Rom interpolation
├── bilinear/  # 2-tap averaging interpolation
└── wiener/    # 6-tap optimized interpolation
```

## WHERE TO LOOK

| Area | Location | Notes |
|------|----------|-------|
| Bilinear interpolation | `src/refine/bilinear/` | 2-tap averaging; fastest path; 3 kernels: H/V/D |
| Bicubic interpolation | `src/refine/bicubic/` | 4-tap Catmull-Rom; smoother than bilinear |
| Wiener interpolation | `src/refine/wiener/` | 6-tap optimized filter; highest quality option |

## CONVENTIONS (REFINE-SPECIFIC)

- Each method directory uses `rust.rs` + `avx2.rs` + `tests.rs`.
- Called from `MVPlane::refine()` as the sub-pixel interpolation backend.
- Method selection uses `SubpelMethod` values:
  - `Bilinear = 0`
  - `Bicubic = 1`
  - `Wiener = 2`
- Output window counts are fixed by pel factor:
  - `pel2`: 3 interpolated windows
  - `pel4`: 15 interpolated windows
- Horizontal/vertical/diagonal passes must stay numerically consistent between scalar and AVX2 paths.

## ANTI-PATTERNS (REFINE)

| Pattern | Status | Replacement |
|---------|--------|-------------|
| Changing `SubpelMethod` numeric values | FORBIDDEN | Keep wire values stable (`0/1/2`) |
| Generating incomplete window sets | FORBIDDEN | Always emit full set for `pel2`/`pel4` |
| Divergent scalar/SIMD coefficients | DENIED | Keep taps/rounding identical across backends |
| Bypassing `MVPlane::refine()` dispatch | DISCOURAGED | Route interpolation through central refine path |
