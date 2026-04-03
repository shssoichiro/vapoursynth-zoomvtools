use crate::mv::MotionVector;

#[derive(Debug, Clone, Copy)]
pub struct FakeBlockData {
    pub x: i32,
    pub y: i32,
    pub vector: MotionVector,
}

impl FakeBlockData {
    pub(crate) const fn update(&mut self, src: MotionVector) {
        self.vector = src;
    }
}
