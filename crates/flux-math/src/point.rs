// A place, in points from the window's top left; y grows downward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    // The same place `by` times as far from the origin.
    #[must_use]
    pub fn scaled(self, by: f32) -> Self {
        Self::new(self.x * by, self.y * by)
    }
}
