# Changelog

## Version 2.1.0

- feat: add temporal weights for degrain and percentage-based scene-change thresholds
- feat: add padded Q14 motion-vector expansion for FlowBlur
- fix: improve compatibility with packed, divided, and overlapping motion-vector data
- fix: support single-level analysis, thin and single-row vector grids, and padded refinement extents
- fix: correct SAD threshold rounding and spatial 16x2 block selection

## Version 2.0.2

- perf: various minor performance cleanups

## Version 2.0.1

- perf: mark error helpers as cold
- perf: elide length checks for `copy_from_slice` in release builds

## Version 2.0.0

- chore!: remove deprecated Cargo features
- chore: re-add static_simd feature (the automation was only half-correct anyway, but the `cpudetect` crate requires re-adding it)
- chore: migrate to `cpudetect` crate

Technically the only breaking changes are to Cargo features, but to be strictly semver-compatible, this is a major version bump.

## Version 1.1.1

- feat: officially complete library interface and publish library c

## Version 1.1.0

- feat: split into separate Rust library crate, which can be used independent of Vapoursynth
- chore: deprecate static_simd feature by automating it
- chore: migrate to rustdct for no C fft dependency
- fix: flow_fps frame count fixes

## Version 1.0.1

- fix: compatibility with Arch Linux Vapoursynth r75
- fix: compatibility with legacy internals (ensure compatibility with other motion vectors tools like RIFE)
- perf: implement AVX2 for flow kernels

## Version 1.0.0-a

- Fixes to instructions and published libraries for Windows users. No functional changes.

## Version 1.0.0

- Initial release, all filters ported
- End-to-end benchmark for full `mc_degrain` flow shows 35% faster on znver4 and 25% faster on znver5 compared to the C plugin
- Further improvements possible, acceleration is not done!
