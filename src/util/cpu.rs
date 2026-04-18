#[cfg(not(feature = "static_simd"))]
cpufeatures::new!(cpuid_avx2, "avx2");

#[cfg(not(feature = "static_simd"))]
pub use cpuid_avx2::get as has_avx2;

#[cfg(feature = "static_simd")]
pub const fn has_avx2() -> bool {
    cfg!(target_feature = "avx2")
}
