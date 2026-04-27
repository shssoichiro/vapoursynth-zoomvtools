#[cfg(all(feature = "avx2", not(feature = "static_simd")))]
#[must_use]
pub fn has_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

#[cfg(all(feature = "avx2", feature = "static_simd"))]
#[must_use]
pub const fn has_avx2() -> bool {
    cfg!(target_feature = "avx2")
}

// Feature set supported by Skylake, Cannon Lake, Cascade Lake, Cooper Lake, and later
#[cfg(all(feature = "avx512", not(feature = "static_simd")))]
#[must_use]
pub fn has_avx512_skylake() -> bool {
    is_x86_feature_detected!("avx512f")
        && is_x86_feature_detected!("avx512cd")
        && is_x86_feature_detected!("avx512vl")
        && is_x86_feature_detected!("avx512dq")
        && is_x86_feature_detected!("avx512bw")
}

#[cfg(all(feature = "avx512", feature = "static_simd"))]
#[must_use]
pub const fn has_avx512_skylake() -> bool {
    cfg!(all(
        target_feature = "avx512f",
        target_feature = "avx512cd",
        target_feature = "avx512vl",
        target_feature = "avx512dq",
        target_feature = "avx512bw",
    ))
}

// Feature set supported by Ice Lake, Tiger Lake, Rocket Lake, Zen 4, and Zen 5
#[cfg(all(feature = "avx512", not(feature = "static_simd")))]
#[must_use]
pub fn cpuid_avx512_znver4() -> bool {
    has_avx512_skylake()
        && is_x86_feature_detected!("avx512vpopcntdq")
        && is_x86_feature_detected!("avx512ifma")
        && is_x86_feature_detected!("avx512vbmi")
        && is_x86_feature_detected!("avx512vnni")
        && is_x86_feature_detected!("avx512vbmi2")
        && is_x86_feature_detected!("avx512bitalg")
        && is_x86_feature_detected!("vpclmulqdq")
        && is_x86_feature_detected!("gfni")
        && is_x86_feature_detected!("vaes")
}

#[cfg(all(feature = "avx512", feature = "static_simd"))]
#[must_use]
pub const fn has_avx512_znver4() -> bool {
    has_avx512_skylake()
        && cfg!(all(
            target_feature = "avx512vpopcntdq",
            target_feature = "avx512ifma",
            target_feature = "avx512vbmi",
            target_feature = "avx512vnni",
            target_feature = "avx512vbmi2",
            target_feature = "avx512bitalg",
            target_feature = "vpclmulqdq",
            target_feature = "gfni",
            target_feature = "vaes",
        ))
}

// Feature set supported by Zen 5.
// We primarily need a separate Zen 5 set to enable some functions that are
// performant on Zen 5's full-width AVX-512 pipeline, but not on Zen 4's half-width pipeline.
#[cfg(all(feature = "avx512", not(feature = "static_simd")))]
#[must_use]
#[expect(dead_code)]
pub fn cpuid_avx512_znver5() -> bool {
    cpuid_avx512_znver4() && is_x86_feature_detected!("avx512vp2intersect")
}

#[cfg(all(feature = "avx512", feature = "static_simd"))]
#[must_use]
#[expect(dead_code)]
pub const fn has_avx512_znver5() -> bool {
    has_avx512_znver4() && cfg!(target_feature = "avx512vp2intersect",)
}
