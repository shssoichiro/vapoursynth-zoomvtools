#[cfg(all(feature = "avx2", not(feature = "static_simd")))]
cpufeatures::new!(cpuid_avx2, "avx2");

#[cfg(all(feature = "avx2", not(feature = "static_simd")))]
pub use cpuid_avx2::get as has_avx2;

#[cfg(all(feature = "avx2", feature = "static_simd"))]
#[must_use]
pub const fn has_avx2() -> bool {
    cfg!(target_feature = "avx2")
}

#[cfg(all(feature = "avx512", not(feature = "static_simd")))]
cpufeatures::new!(
    cpuid_avx512icl,
    "avx512f",
    "avx512cd",
    "avx512bw",
    "avx512dq",
    "avx512vl",
    "avx512ifma"
);

#[cfg(all(feature = "avx512", not(feature = "static_simd")))]
pub use cpuid_avx512icl::get as has_avx512icl;

#[cfg(all(feature = "avx512", feature = "static_simd"))]
#[must_use]
pub const fn has_avx512icl() -> bool {
    cfg!(all(
        target_feature = "avx512f",
        target_feature = "avx512cd",
        target_feature = "avx512bw",
        target_feature = "avx512dq",
        target_feature = "avx512vl",
        target_feature = "avx512ifma"
    ))
}
