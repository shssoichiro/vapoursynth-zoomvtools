use anyhow::{Context, Result};
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};

pub fn create_test_env(
    width: usize,
    height: usize,
    format: PresetFormat,
    frames: usize,
) -> Result<Environment> {
    let format = i32::from(FormatID::from(format));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width={width}, height={height}, format={format}, length={frames})
clip.set_output()
"#,
    );

    let env = Environment::from_script(&script).context(
        "failed to initialize VapourSynth test environment from script; verify libvapoursynth-script.so, Python vapoursynth module, and VSSCRIPT_PATH",
    )?;
    Ok(env)
}

macro_rules! verify_asm {
    (ret $module:ident, $func:ident($($args:expr),* $(,)?)) => {{
        #[allow(unused_unsafe)]
        if stringify!($module) != "rust" {
            let rust_result = super::rust::$func($($args),*);
            let simd_result = unsafe { super::$module::$func($($args),*) };
            assert_eq!(rust_result, simd_result,
                "Mismatch between Rust and {} in {}",
                stringify!($module),
                stringify!($func)
            );
            simd_result
        } else {
            super::$module::$func($($args),*)
        }
    }};
    ($module:ident, $func:ident($dest:expr, $($args:expr),* $(,)?)) => {{
        #[allow(unused_unsafe)]
        if stringify!($module) != "rust" {
            // Compare the rust version against the SIMD version we are testing.
            let mut rust_dest = $dest.clone();
            super::rust::$func(
                &mut rust_dest,
                $($args),*
            );
            unsafe {
                super::$module::$func(
                    $dest,
                    $($args),*
                );
            }

            assert_eq!(rust_dest, *$dest,
                "Mismatch between Rust and {} in {}",
                stringify!($module),
                stringify!($func)
            );
        } else {
            // We are testing the rust version directly
            unsafe {
                super::$module::$func(
                    $dest,
                    $($args),*
                );
            }
        }
    }};
}

pub fn should_run(module: &str) -> bool {
    match module {
        #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
        "avx2" => crate::util::has_avx2(),
        #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
        "avx512" => crate::util::has_avx512_skylake(),
        _ => true,
    }
}
