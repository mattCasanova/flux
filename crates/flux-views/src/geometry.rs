use flux_renderer::Rect;

// In pixels, from the window's top left, like `Rect`.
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
}

// The left and top edges are inside, the right and bottom are not, so
// a point between two rects that touch is in exactly one.
pub(crate) fn inside(rect: Rect, point: Point) -> bool {
    point.x >= rect.x
        && point.x < rect.x + rect.width
        && point.y >= rect.y
        && point.y < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use flux_renderer::Rect;

    use super::{Point, inside};

    const RECT: Rect = Rect::new(10.0, 20.0, 30.0, 40.0);

    #[test]
    fn the_top_left_corner_is_inside() {
        assert!(inside(RECT, Point::new(10.0, 20.0)));
    }

    #[test]
    fn the_right_and_bottom_edges_are_outside() {
        assert!(!inside(RECT, Point::new(40.0, 30.0)));
        assert!(!inside(RECT, Point::new(20.0, 60.0)));
    }

    #[test]
    fn a_point_beside_the_rect_is_outside() {
        assert!(!inside(RECT, Point::new(9.9, 30.0)));
        assert!(!inside(RECT, Point::new(20.0, 19.9)));
    }
}
