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
  - [x] Similar performance to C
- [ ] Recalculate
  - [x] Equivalent output to C
  - [ ] Similar performance to C (untested)
- [ ] Compensate
- [ ] Degrain1
- [ ] Degrain2
- [ ] Degrain3
- [ ] Mask
- [ ] Finest
- [ ] Flow
- [ ] FlowBlur
- [ ] FlowInter
- [ ] FlowFPS
- [ ] BlockFPS
- [ ] SCDetection
- [ ] DepanAnalyse
- [ ] DepanEstimate
- [ ] DepanCompensate
- [ ] DepanStabilise

## Tracing

Perfetto tracing is available behind the optional `tracing` cargo feature.

```bash
# Build with tracing enabled
cargo build --features tracing

# Install the tracing-enabled plugin
sudo cp target/debug/libvapoursynth_zoomvtools.so /usr/lib/vapoursynth/

# Generate a trace while running a VapourSynth script
ZOOMV_PERFETTO_TRACE=/tmp/zoomvtools.pftrace vspipe script.vpy - > /dev/null
```

Open `/tmp/zoomvtools.pftrace` in https://ui.perfetto.dev. If `ZOOMV_PERFETTO_TRACE` is unset,
the feature stays effectively no-op at runtime.

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
