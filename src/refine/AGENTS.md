# REFINEMENT KNOWLEDGE BASE

**Generated:** 2026-04-17

## OVERVIEW

Sub-pixel interpolation filters for motion search refinement. Provides half-pixel and quarter-pixel samples.

## STRUCTURE

```
src/refine/
├── bicubic/   # 4-tap Catmull-Rom
├── bilinear/  # 2-tap averaging (3 kernels: H/V/D)
├── wiener/    # 6-tap optimized
└── refine.rs  # Module root, dispatch
```

## WHERE TO LOOK

| Area | Location | Notes |
|------|----------|-------|
| Bilinear | `bilinear/` | 2-tap averaging; fastest; 3 kernels: H/V/D |
| Bicubic | `bicubic/` | 4-tap Catmull-Rom; smoother than bilinear |
| Wiener | `wiener/` | 6-tap optimized; highest quality |

## CONVENTIONS (REFINE-SPECIFIC)

- Each method directory: `rust.rs` + `avx2.rs` + `tests.rs`.
- Called from `MVPlane::refine()` as sub-pixel interpolation backend.
- `SubpelMethod` values: `Bilinear = 0`, `Bicubic = 1`, `Wiener = 2`. Never change numeric values.
- Output window counts fixed by pel factor: `pel2` = 3 windows, `pel4` = 15 windows.
- H/V/D passes must stay numerically consistent between scalar and AVX2 paths.

## ANTI-PATTERNS (REFINE)

| Pattern | Status | Replacement |
|---------|--------|-------------|
| Changing `SubpelMethod` numeric values | FORBIDDEN | Keep wire values stable (`0/1/2`) |
| Generating incomplete window sets | FORBIDDEN | Always emit full set for `pel2`/`pel4` |
| Divergent scalar/SIMD coefficients | DENIED | Keep taps/rounding identical |
| Bypassing `MVPlane::refine()` dispatch | DISCOURAGED | Route through central refine path |
