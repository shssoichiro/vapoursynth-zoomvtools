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
- [x] Recalculate
  - [x] Equivalent output to C
  - [ ] Similar performance to C (~3% slower)
- [x] Compensate
  - [x] Equivalent output to C
  - [ ] Similar performance to C (mostly equivalent, overlap path is ~3% slower)
- [x] Degrain1-6
  - [x] Equivalent output to C
  - [x] Similar performance to C
- [x] Mask
  - [x] Equivalent output to C
  - [ ] Similar performance to C (~3% slower)
- [x] Finest
  - [x] Equivalent output to C
  - [ ] Similar performance to C (10-25% slower)
- [x] Flow
  - [x] Equivalent output to C
  - [ ] Similar performance to C (~3% slower)
- [x] FlowBlur
  - [x] Equivalent output to C
  - [ ] Similar performance to C (~3% slower)
- [x] FlowInter
  - [x] Equivalent output to C
  - [ ] Similar performance to C (~2% slower)
- [x] FlowFPS
  - [x] Equivalent output to C
  - [x] Similar performance to C
- [x] BlockFPS
  - [x] Equivalent output to C
  - [ ] Similar performance to C (mostly equivalent, modes 4 and 7 are ~3% slower)
- [x] SCDetection
  - [x] Equivalent output to C
  - [x] Similar performance to C

The Depan\* filters in the C plugin all appear to have major bugs. Some segfault on all inputs. This indicates they are likely not used in production. Therefore, these will not be ported.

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

## Coz Profiling

Coz causal profiling is available behind optional `coz` cargo feature.

```bash
# Build debug-info-enabled binary with Coz tracepoints
cargo build --profile relwithdebug --features coz

# Install Coz-enabled plugin so vspipe loads target/relwithdebug build
sudo cp target/relwithdebug/libvapoursynth_zoomvtools.so /usr/lib/vapoursynth/

# Example: run VapourSynth script under Coz
coz run --- vspipe script.vpy --
```

Coz currently targets frame latency in `Analyse` and `Recalculate`, plus plane completion
throughput in `PlaneOfBlocks`. Coz works on Linux and needs DWARF debug info for useful
reports. Repository already provides `relwithdebug` cargo profile, so prefer that profile
instead of changing default release settings.

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
