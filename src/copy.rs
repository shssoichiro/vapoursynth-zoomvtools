use std::num::NonZeroUsize;

pub type CopyFn = unsafe fn(
    dest: *mut u8,
    dest_pitch: NonZeroUsize,
    src: *const u8,
    src_pitch: NonZeroUsize,
) -> u64;
