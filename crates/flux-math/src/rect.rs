use crate::point::Point;
use crate::size::Size;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    #[must_use]
    pub const fn right(self) -> f32 {
        self.origin.x + self.size.width
    }

    #[must_use]
    pub const fn bottom(self) -> f32 {
        self.origin.y + self.size.height
    }

    // The left and top edges are inside, the right and bottom are not,
    // so a point between two rects that touch is in exactly one.
    #[must_use]
    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }
}
