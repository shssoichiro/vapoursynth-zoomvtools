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

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
