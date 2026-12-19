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

#[cfg(test)]
mod tests {
    use super::Rect;
    use crate::point::Point;

    const RECT: Rect = Rect::new(10.0, 20.0, 30.0, 40.0);

    #[test]
    fn its_far_edges_are_its_origin_plus_its_size() {
        assert_eq!((RECT.right(), RECT.bottom()), (40.0, 60.0));
    }

    #[test]
    fn the_top_left_corner_is_inside() {
        assert!(RECT.contains(Point::new(10.0, 20.0)));
    }

    #[test]
    fn the_right_and_bottom_edges_are_outside() {
        assert!(!RECT.contains(Point::new(40.0, 30.0)));
        assert!(!RECT.contains(Point::new(20.0, 60.0)));
    }

    #[test]
    fn a_point_beside_the_rect_is_outside() {
        assert!(!RECT.contains(Point::new(9.9, 30.0)));
    }

    #[test]
    fn a_point_on_the_line_between_two_rects_is_in_one() {
        let left = Rect::new(0.0, 0.0, 10.0, 10.0);
        let right = Rect::new(10.0, 0.0, 10.0, 10.0);
        let on_the_line = Point::new(10.0, 5.0);
        assert!(!left.contains(on_the_line));
        assert!(right.contains(on_the_line));
    }

    #[test]
    fn a_rect_with_no_size_holds_nothing() {
        let empty = Rect::new(5.0, 5.0, 0.0, 0.0);
        assert!(!empty.contains(Point::new(5.0, 5.0)));
    }
}
