# REDUCE KNOWLEDGE BASE

**Generated:** 2026-04-06

## OVERVIEW

Downsampling filters used for pyramid construction at 2x reduction.
Implements quality/speed trade-offs selected by reduce mode.

## STRUCTURE

```
src/reduce/
├── average/
├── triangle/
├── bilinear/
├── quadratic/
└── cubic/
```

## WHERE TO LOOK

| Path | Role | Notes |
|------|------|-------|
| `average/` | 2x2 box filter | Fastest option; baseline speed path |
| `triangle/` | 3-tap kernel | Weights `(1/4, 1/2, 1/4)` |
| `bilinear/` | 4-tap weighted | Midpoint between speed and smoothness |
| `quadratic/` | 6-tap kernel | Best quality option |
| `cubic/` | 6-tap kernel | Preserves sharp detail |

## CONVENTIONS (REDUCE-SPECIFIC)

- Two-pass flow: vertical pass then horizontal pass.
- Each filter directory keeps `rust.rs`, `avx2.rs`, and `tests.rs`.
- Kernel coefficients are documented in each filter's `rust.rs`.
- Entry point is consumed by `MVPlane::reduce_to()`.
- Keep per-pass behavior equivalent between scalar and AVX2 paths.
- Keep edge handling identical across all filter variants.

## ANTI-PATTERNS

- Mixing horizontal+vertical math in one pass; breaks shared pass semantics.
- Diverging coefficients between scalar and AVX2 implementations.
- Changing kernel constants without updating docs and tests in the same filter.
- Per-call scratch allocation in hot loops instead of reusable buffers.
