#[cfg(test)]
mod tests;

#[cfg(all(target_arch = "x86_64", feature = "avx2"))]
mod avx2;
mod rust;

use std::num::{NonZeroU8, NonZeroUsize};

use anyhow::Result;
use fftw::{
    plan::{R2RPlan, R2RPlan32},
    types::{Flag, R2RKind},
};
use semisafe::slice::get as semisafe_get;
use semisafe::slice::get_mut as semisafe_get_mut;

use crate::util::Pixel;

pub struct DctHelper {
    size_x: NonZeroUsize,
    size_y: NonZeroUsize,
    bits_per_sample: NonZeroU8,
    dct_shift: usize,
    dct_shift0: usize,

    plan: R2RPlan32,
    src: Box<[f32]>,
    src_dct: Box<[f32]>,
}

impl DctHelper {
    #[inline]
    pub fn new(
        size_x: NonZeroUsize,
        size_y: NonZeroUsize,
        bits_per_sample: NonZeroU8,
    ) -> Result<Self> {
        let size_2d = size_y.saturating_mul(size_x);
        let mut cur_size = 1usize;
        let mut dct_shift = 0usize;
        while cur_size < size_2d.get() {
            dct_shift += 1;
            cur_size <<= 1;
        }
        let dct_shift0 = dct_shift + 2;

        let src = vec![0.0; size_2d.get()].into_boxed_slice();
        let src_dct = vec![0.0; size_2d.get()].into_boxed_slice();
        let this = DctHelper {
            size_x,
            size_y,
            bits_per_sample,
            dct_shift,
            dct_shift0,
            plan: R2RPlan32::aligned(
                &[size_x.get(), size_y.get()],
                R2RKind::FFTW_REDFT10,
                Flag::ESTIMATE,
            )?,
            src,
            src_dct,
        };
        Ok(this)
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "dct::bytes_2d")
    )]
    #[inline]
    pub fn bytes_2d<T: Pixel>(
        &mut self,
        src_plane: &[T],
        src_pitch: NonZeroUsize,
        dct_plane: &mut [T],
        dct_pitch: NonZeroUsize,
    ) -> Result<()> {
        self.pixels_to_float_src(src_plane, src_pitch);
        self.plan.r2r(&mut self.src, &mut self.src_dct)?;
        self.float_src_to_pixels(dct_plane, dct_pitch);

        Ok(())
    }

    #[inline]
    pub fn pixels_to_float_src<T: Pixel>(&mut self, src_plane: &[T], src_pitch: NonZeroUsize) {
        for j in 0..(self.size_y.get()) {
            let f_src = semisafe_get_mut(
                semisafe_get_mut(&mut self.src, j * self.size_x.get()..),
                ..self.size_x.get(),
            );
            let p_src = semisafe_get(
                semisafe_get(src_plane, j * src_pitch.get()..),
                ..self.size_x.get(),
            );
            for (f, p) in f_src.iter_mut().zip(p_src.iter()) {
                *f = p.to_f32().expect("fits in f32");
            }
        }
    }

    #[inline]
    pub fn float_src_to_pixels<T: Pixel>(&self, dst: &mut [T], dst_pitch: NonZeroUsize) {
        #[cfg(all(target_arch = "x86_64", feature = "avx2"))]
        if crate::util::has_avx2() {
            // PERF: 95% faster than scalar on width >= 8
            // SAFETY: Runtime CPU detection above guarantees AVX2 support.
            unsafe {
                avx2::float_src_to_pixels(
                    dst,
                    dst_pitch,
                    &self.src_dct,
                    self.size_x,
                    self.size_y,
                    self.bits_per_sample,
                    self.dct_shift,
                    self.dct_shift0,
                );
            }
            return;
        }

        rust::float_src_to_pixels(
            dst,
            dst_pitch,
            &self.src_dct,
            self.size_x,
            self.size_y,
            self.bits_per_sample,
            self.dct_shift,
            self.dct_shift0,
        );
    }

    #[cfg(feature = "bench")]
    #[inline]
    pub fn src_dct_mut(&mut self) -> &mut [f32] {
        &mut self.src_dct
    }
}
