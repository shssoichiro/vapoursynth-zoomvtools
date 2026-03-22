#[cfg(all(target_arch = "x86_64", not(feature = "static_simd")))]
cpufeatures::new!(cpuid_avx2, "avx2");

#[cfg(all(target_arch = "x86_64", not(feature = "static_simd")))]
pub use cpuid_avx2::get as has_avx2;

#[cfg(all(target_arch = "x86_64", feature = "static_simd"))]
pub const fn has_avx2() -> bool {
    cfg_if::cfg_if! {
        if #[cfg(target_feature = "avx2")] {
            true
        } else {
            false
        }
    }
}
