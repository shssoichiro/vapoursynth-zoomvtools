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

## Installation

The latest release tag will contain compiled libraries for Windows and Linux. Each will have a Generic x86_64 and a Zen3 Optimized version. Download the one best suited for your machine (Zen3 = Ryzen 5xxx or newer) and place it in your Vapoursynth libraries folder.

## Optimized Compilation

For the most optimized build, you can compile from source. This will require a recent version of the Rust compiler, which you can obtain via [https://rustup.rs/](Rustup).

Once you have Rustup installed, you can clone this repository and change into the cloned directory. The following command will produce the most optimized possible library for your machine:

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --features static_simd
```

After this is complete, you can copy the built library from `target/release/libvapoursynth_zoomvtools.{so|dll}` (depending on OS) to your Vapoursynth libraries folder.

Because this enables optimizations targeted for your specific CPU, it may have worse performance or not run at all on other CPUs, so it is not recommended to redistribute libraries build with these optimizations unless you know what you are doing.

## AI Disclosure

AI tooling has been used to assist in some aspects such as documentation, testing, and debugging. The filter code has been manually ported from the C plugin by a human.
