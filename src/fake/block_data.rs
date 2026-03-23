use crate::mv::MotionVector;

#[derive(Debug, Clone, Copy)]
pub struct FakeBlockData {
    // TODO: are these used later?
    #[allow(dead_code)]
    pub x: i32,
    #[allow(dead_code)]
    pub y: i32,
    pub vector: MotionVector,
}

impl FakeBlockData {
    pub(crate) const fn update(&mut self, src: MotionVector) {
        self.vector = src;
    }
}
