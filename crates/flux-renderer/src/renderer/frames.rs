//! The lines round the panes: divider lines, and the border of the
//! focused pane. A click asks the line drawn later.

use super::tree;
use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::{Color, Rect};

/// Which line of the frames a point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameHit {
    /// The divider in this gutter, counting from the first drawn.
    Divider(u16),
    /// One side of the border round the focused pane.
    Border(FrameSide),
}

/// One side of the border round the focused pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameSide {
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
    /// The left edge.
    Left,
    /// The right edge.
    Right,
}

/// The divider lines and the focused pane's border.
pub(crate) struct Place {
    /// The cells last drawn, dividers then border sides.
    pub(crate) instances: Vec<CellInstance>,
    boxes: Vec<(FrameHit, Rect)>,
}

impl Place {
    /// Nothing drawn.
    pub(crate) const fn new() -> Self {
        Self {
            instances: Vec::new(),
            boxes: Vec::new(),
        }
    }

    /// Forget every line.
    pub(crate) fn clear(&mut self) {
        self.instances.clear();
        self.boxes.clear();
    }

    /// Draw `rect` in `color`, answering `hit`. The last line drawn
    /// is the one in front.
    pub(crate) fn push(&mut self, hit: FrameHit, rect: Rect, color: Color) {
        self.instances.push(CellInstance::solid(
            [rect.x, rect.y],
            [rect.width, rect.height],
            color,
        ));
        self.boxes.push((hit, rect));
    }

    /// Which line holds (`x`, `y`). The one drawn later, where two do.
    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<FrameHit> {
        let area = tree::cover(&self.boxes)?;
        tree::of(area, &self.boxes).hit(x, y).copied()
    }
}

impl Renderer {
    /// Which frame line (`x`, `y`), in pixels, is over.
    ///
    /// A line's left and top edges count. Its right and bottom edges
    /// do not. The line drawn later answers where two overlap. A
    /// press is not taken here.
    #[must_use]
    pub fn frame_hit(&self, x: f32, y: f32) -> Option<FrameHit> {
        self.frames.hit(x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameHit, FrameSide, Place};
    use flux_types::{Color, Rect};

    /// The border is drawn after the divider, so it answers where
    /// they overlap. A line's right and bottom edges do not count.
    #[test]
    fn the_later_line_is_in_front() {
        let mut lines = Place::new();
        lines.push(
            FrameHit::Divider(0),
            Rect::new(10.0, 0.0, 1.0, 40.0),
            Color::new(1.0, 0.0, 0.0, 1.0),
        );
        lines.push(
            FrameHit::Border(FrameSide::Top),
            Rect::new(0.0, 0.0, 20.0, 2.0),
            Color::new(0.0, 1.0, 0.0, 1.0),
        );
        let asks = [
            (10.0, 0.0, Some(FrameHit::Border(FrameSide::Top))),
            (10.0, 10.0, Some(FrameHit::Divider(0))),
            (4.0, 1.0, Some(FrameHit::Border(FrameSide::Top))),
            (10.0, 40.0, None),
            (11.0, 1.0, Some(FrameHit::Border(FrameSide::Top))),
            (9.0, 10.0, None),
        ];
        let mut missed = 0;
        for (x, y, want) in asks {
            if lines.hit(x, y) != want {
                missed += 1;
            }
        }
        assert_eq!(missed, 0);
    }

    /// A line with no width holds nothing, not even its corner.
    #[test]
    fn a_line_with_no_width_holds_nothing() {
        let mut lines = Place::new();
        lines.push(
            FrameHit::Divider(1),
            Rect::new(0.0, 0.0, 0.0, 10.0),
            Color::new(0.0, 0.0, 0.0, 1.0),
        );
        assert_eq!(lines.hit(0.0, 0.0), None);
    }

    /// No line is up, so no point is on one.
    #[test]
    fn no_frame_holds_nothing() {
        assert_eq!(Place::new().hit(0.0, 0.0), None);
    }
}
