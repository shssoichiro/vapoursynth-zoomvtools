coverage:
    cargo llvm-cov --lcov --output-path=lcov.info --ignore-filename-regex tests\.rs
    genhtml lcov.info --dark-mode --flat --missed --output-directory target/coverage_html

# Run e2e tests with coverage (includes instrumented library coverage)
coverage-e2e:
    source <(cargo llvm-cov show-env --export-prefix) && \
    cargo build && \
    sudo cp target/debug/libvapoursynth_zoomvtools.so $(python3 -c "import vapoursynth; print(vapoursynth.get_plugin_dir())")/ && \
    cargo llvm-cov test --features e2e --no-clean --lcov --output-path=lcov.info --ignore-filename-regex tests\.rs && \
    genhtml lcov.info --dark-mode --flat --missed --output-directory target/coverage_html

codecov:
    cargo llvm-cov --codecov --output-path codecov.json --ignore-filename-regex tests\.rs

codecov-upload:
    just codecov
    codecov --token "$ZOOMV_CODECOV_TOKEN" --file codecov.json --required

# Install optimized release build
install:
    RUSTFLAGS="-C target-cpu=native" cargo build --release --no-default-features --features static_simd,avx512,system_fftw
    sudo cp target/release/libvapoursynth_zoomvtools.so $(python3 -c "import vapoursynth; print(vapoursynth.get_plugin_dir())")/libzoomvtools.so

# Install debug build
install-debug:
    cargo build
    sudo cp target/debug/libvapoursynth_zoomvtools.so $(python3 -c "import vapoursynth; print(vapoursynth.get_plugin_dir())")/libzoomvtools.so

# Install release-with-debuginfo build
install-relwithdebug:
    RUSTFLAGS="-C target-cpu=native -C force-frame-pointers=yes" cargo build --profile relwithdebug --no-default-features --features static_simd,avx512,system_fftw
    sudo cp target/relwithdebug/libvapoursynth_zoomvtools.so $(python3 -c "import vapoursynth; print(vapoursynth.get_plugin_dir())")/libzoomvtools.so

# Install release build with tracing
install-tracing:
    cargo build --release --no-default-features --features static_simd,avx512,system_fftw,tracing
    sudo cp target/release/libvapoursynth_zoomvtools.so $(python3 -c "import vapoursynth; print(vapoursynth.get_plugin_dir())")/libzoomvtools.so

# Run the benchmark suite
bench:
    cargo bench --features bench

# Build the benchmark suite without running it
bench-build:
    cargo bench --features bench --no-run

# Pre-commit action to verify code quality
precommit:
    cargo fmt
    cargo clippy -- -D warnings
    cargo clippy --no-default-features -- -D warnings
    cargo clippy --no-default-features --features avx2 -- -D warnings
    cargo clippy --features static_simd -- -D warnings
    cargo clippy --tests -- -D warnings
    just e2e
    just bench-build

# Run end-to-end tests (requires C MVTools)
e2e:
    just install-debug
    cargo test --features e2e

# Check if C MVTools is installed
check-mvtools:
    @python3 -c "import vapoursynth as vs; core = vs.core; core.mv.Super" 2>/dev/null && echo "C MVTools is installed" || echo "C MVTools NOT found - install vapoursynth-plugin-mvtools"
