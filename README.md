# vapoursynth-zoomvtools

Zoomy MV tools, written in Rust.

## Why?

- For fun and science
- See what improvements can be made by using Rust which offers a lot of easier-to-use testing and benchmarking utilities than C++

## Goals

- Fast
- Works
- Minimal unsafe outside of SIMD code
- Test Coverage

## Done

- [x] Super
  - [x] Equivalent output to C
  - [x] Similar performance to C
- [x] Analyse
  - [x] Equivalent output to C
  - [ ] Similar performance to C
    - [ ] SAD (about 10% slower)
    - [x] SATD
    - [ ] DCT (twice as slow)
- [x] Recalculate
  - [x] Equivalent output to C
  - [ ] Similar performance to C (intrinsically related to Analyse performance)
- [x] Compensate
  - [x] Equivalent output to C
  - [ ] Similar performance to C (benchmarks are dependent on Analyse performance)
- [x] Degrain1-6
  - [x] Equivalent output to C
  - [ ] Similar performance to C (benchmarks are dependent on Analyse performance)
- [x] Mask
  - [x] Equivalent output to C
  - [ ] Similar performance to C (benchmarks are dependent on Analyse performance)
- [x] Finest
  - [x] Equivalent output to C
  - [ ] Similar performance to C (going to delay performance analysis for the rest of these until everything is working first)
- [x] Flow
  - [x] Equivalent output to C
  - [ ] Similar performance to C
- [x] FlowBlur
  - [x] Equivalent output to C
  - [ ] Similar performance to C
- [x] FlowInter
  - [x] Equivalent output to C
  - [ ] Similar performance to C
- [x] FlowFPS
  - [x] Equivalent output to C
  - [ ] Similar performance to C
- [x] BlockFPS
  - [x] Equivalent output to C
  - [ ] Similar performance to C
- [x] SCDetection
  - [x] Equivalent output to C
  - [x] Similar performance to C (no performance intensive code)
- [x] DepanAnalyse
  - [x] Equivalent output to C (as far as I know--C filter always segfaults)
  - [x] Similar performance to C (N/A)
- [x] DepanEstimate
  - [x] Equivalent output to C (mostly--fixes some C bugs)
  - [ ] Similar performance to C
- [ ] DepanCompensate
  - [ ] Equivalent output to C
  - [ ] Similar performance to C
- [ ] DepanStabilise
  - [ ] Equivalent output to C
  - [ ] Similar performance to C

## Tracing

Perfetto tracing is available behind the optional `tracing` cargo feature.

```bash
# Build and install the tracing-enabled plugin
just install-tracing

# Generate a trace while running a VapourSynth script
ZOOMV_PERFETTO_TRACE=/tmp/zoomvtools.pftrace vspipe script.vpy --
```

Open `/tmp/zoomvtools.pftrace` in https://ui.perfetto.dev. If `ZOOMV_PERFETTO_TRACE` is unset,
the feature stays effectively no-op at runtime.

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
