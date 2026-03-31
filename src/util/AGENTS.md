# UTIL KNOWLEDGE BASE

**Generated:** 2026-03-31

## OVERVIEW

Performance utility layer: typed function-pointer dispatch, pixel abstraction, CPU feature gating, math helpers.
Holds hot-path primitives used by SAD/SATD/luma code and search kernels.

## STRUCTURE

```
src/util/
├── block_functions.rs   # Function pointer aliases + BlockFunctions table
├── cpu.rs               # Runtime CPU feature checks
├── math.rs              # Math facade re-exports
├── math/                # Low-level math helpers and intrinsics glue
├── plane.rs             # Plane-oriented helpers shared by filters/search
└── tests.rs             # util-level tests

src/sad/                 # SAD kernels (consumes util dispatch/types)
src/satd/                # SATD kernels (consumes util dispatch/types)
src/luma/                # Luma sum kernels (consumes util dispatch/types)
```

## WHERE TO LOOK

| Task | Location | Notes |
|------|----------|-------|
| SAD function selection | `src/util/block_functions.rs`, `src/sad/` | `SadFn` typedef + kernel providers |
| SATD function selection | `src/util/block_functions.rs`, `src/satd/` | `SatdFn` typedef + kernel providers |
| Luma sum function selection | `src/util/block_functions.rs`, `src/luma/` | `LumaSumFn` typedef + sum kernels |
| Pixel trait + conversions | `src/util.rs` | Generic pixel API for `u8`/`u16` paths |
| CPU feature detection | `src/util/cpu.rs` | AVX2 capability gate for runtime selection |

## CONVENTIONS (UTIL-SPECIFIC)

- Function pointer aliases are canonical API between call sites and kernel modules: `SadFn`, `SatdFn`, `LumaSumFn`.
- Use `BlockFunctions` when per-block/per-format function pointers are chosen once and reused in loops.
- Runtime implementation selection uses `cfg_if!` + `has_avx2()` gate; keep decision at boundary, not inside inner loops.
- `Pixel` trait is the generic seam for bit depth; new utility helpers must stay compatible with both `u8` and `u16` implementations.
- Keep function signatures dispatch-friendly (plain pointers/strides/dims), avoid closure-based hot-path APIs.

## ANTI-PATTERNS (UTIL)

| Pattern | Status | Replacement |
|---------|--------|-------------|
| Rechecking CPU features inside pixel/block loops | FORBIDDEN | Select function pointers once, then call directly |
| Branching on bit depth in hot loops | WARN | Route via `Pixel` + preselected function pointer |
| Allocating temporary buffers in per-block utility calls | WARN | Reuse caller-owned scratch storage |
| Ad-hoc dispatch tables local to callers | DISCOURAGED | Centralize in `BlockFunctions` |
