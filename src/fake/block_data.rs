use crate::mv::MotionVector;

#[derive(Debug, Clone, Copy)]
pub struct FakeBlockData {
    pub x: i32,
    pub y: i32,
    pub vector: MotionVector,
}
