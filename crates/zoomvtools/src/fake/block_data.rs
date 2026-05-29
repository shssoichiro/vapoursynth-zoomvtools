use crate::mv::MotionVector;

#[derive(Debug, Clone, Copy)]
/// Decoded block entry from a packed vector stream.
pub struct FakeBlockData {
    /// Block origin on the analysis grid, in pixels.
    pub x: i32,
    /// Block origin on the analysis grid, in pixels.
    pub y: i32,
    /// Motion vector stored for this block.
    pub vector: MotionVector,
}

impl FakeBlockData {
    pub(crate) const fn update(&mut self, src: MotionVector) {
        self.vector = src;
    }
}
