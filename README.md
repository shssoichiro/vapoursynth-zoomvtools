# vapoursynth-zoomvtools

Zoomy MV tools, written in Rust.

The repository is a Cargo workspace with two crates:

- `zoomvtools`: reusable core library with no `vapoursynth` dependency
- `vapoursynth-zoomvtools`: the VapourSynth plugin wrapper exposed as `core.zoomv.*`

## Why?

- For fun and science
- See what improvements can be made by using Rust which offers a lot of easier-to-use testing and benchmarking utilities than C++

## Goals

- Fast
- Works
- Minimal unsafe outside of SIMD code
- Test Coverage

## Installation

The latest release tag will contain compiled libraries for Windows and Linux.

**Linux users**: Download the `.so` library and place it in your VapourSynth plugins folder. You will also need to install the `fftw` library, which is most easily obtainable via your system package manager.

**Windows users**: Download the `.zip` archive and extract the files. You will need to copy the `zoomvtools` dll and the two `fftw` dlls to your VapourSynth plugins folder.

## Optimized Compilation

For the most optimized build, you can compile from source. This will require a recent version of the Rust compiler, which you can obtain via [https://rustup.rs/](Rustup).

Once you have Rustup installed, you can clone this repository and change into the cloned directory. The following command will produce the most optimized possible library for your machine:

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release
```

After this is complete, you can copy the built library from `target/release/libvapoursynth_zoomvtools.{so|dll}` (depending on OS) to your Vapoursynth libraries folder.

Because this enables optimizations targeted for your specific CPU, it may have worse performance or not run at all on other CPUs, so it is not recommended to redistribute libraries build with these optimizations unless you know what you are doing. To compile a generic, distributable library, omit the `RUSTFLAGS` portion of the build command.

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
