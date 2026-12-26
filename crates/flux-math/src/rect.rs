use crate::padding::Padding;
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

    // What is left inside the padding. A rect smaller than its
    // padding leaves no width or no height, still that far in.
    #[must_use]
    pub const fn inset(self, padding: Padding) -> Self {
        Self::new(
            self.origin.x + padding.across,
            self.origin.y + padding.down,
            (self.size.width - 2.0 * padding.across).max(0.0),
            (self.size.height - 2.0 * padding.down).max(0.0),
        )
    }

    // Where they share nothing it has no width or no height, at a
    // place both could have reached, and holds no point.
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        let left = self.origin.x.max(other.origin.x);
        let top = self.origin.y.max(other.origin.y);
        let right = self.right().min(other.right()).max(left);
        let bottom = self.bottom().min(other.bottom()).max(top);
        Self::new(left, top, right - left, bottom - top)
    }

    // The left and top edges are inside, the right and bottom are not,
    // so a point between two rects that touch is in exactly one.
    // The same rect where every place and length is `by` times as far
    // from the origin.
    #[must_use]
    pub fn scaled(self, by: f32) -> Self {
        Self {
            origin: self.origin.scaled(by),
            size: Size::new(self.size.width * by, self.size.height * by),
        }
    }

    #[must_use]
    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }
}
