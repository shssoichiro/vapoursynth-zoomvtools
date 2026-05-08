# Changelog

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
