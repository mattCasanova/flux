//! The lines round the panes: divider lines, and the border of the
//! focused pane. A click asks the line drawn later.

use super::tree;
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::Screen;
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

/// What one painting of the frames was asked to show.
#[derive(Debug)]
pub(crate) struct Asked<'a> {
    gutters: &'a [Rect],
    focused: Option<Rect>,
    room: Rect,
    outer: Rect,
}

impl<'a> Asked<'a> {
    /// The frames as they were asked for.
    pub(crate) const fn new(
        gutters: &'a [Rect],
        focused: Option<Rect>,
        room: Rect,
        outer: Rect,
    ) -> Self {
        Self {
            gutters,
            focused,
            room,
            outer,
        }
    }
}

/// What the lines were last painted from.
struct Kept {
    gutters: Vec<Rect>,
    focused: Option<Rect>,
    room: Rect,
    outer: Rect,
    screen: Screen,
}

/// The divider lines and the focused pane's border.
pub(crate) struct Place {
    /// The cells last drawn, dividers then border sides.
    pub(crate) instances: Vec<CellInstance>,
    boxes: Vec<(FrameHit, Rect)>,
    /// Dropped when the lines are cleared, so the next paint is sent.
    kept: Option<Kept>,
}

impl Place {
    /// Nothing drawn.
    pub(crate) const fn new() -> Self {
        Self {
            instances: Vec::new(),
            boxes: Vec::new(),
            kept: None,
        }
    }

    /// Forget every line, and what they were painted from.
    pub(crate) fn clear(&mut self) {
        self.instances.clear();
        self.boxes.clear();
        self.kept = None;
    }

    /// Whether these lines were painted from `asked` on `screen`.
    pub(crate) fn same(&self, asked: &Asked<'_>, screen: &Screen) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        (
            kept.gutters.as_slice(),
            kept.focused,
            kept.room,
            kept.outer,
            &kept.screen,
        ) == (
            asked.gutters,
            asked.focused,
            asked.room,
            asked.outer,
            screen,
        )
    }

    /// Remember this painting.
    pub(crate) fn keep(&mut self, asked: &Asked<'_>, screen: Screen) {
        self.kept = Some(Kept {
            gutters: asked.gutters.to_vec(),
            focused: asked.focused,
            room: asked.room,
            outer: asked.outer,
            screen,
        });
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
    use super::{Asked, FrameHit, FrameSide, Place};
    use crate::ui::kit::Screen;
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

    /// The same lines on the same screen are the ones already painted.
    /// A different gutter, a different screen, or a clear, is not.
    #[test]
    fn the_same_lines_are_the_ones_painted() {
        let room = Rect::new(0.0, 0.0, 10.0, 10.0);
        let outer = Rect::new(0.0, 0.0, 12.0, 12.0);
        let gutters = [Rect::new(1.0, 2.0, 3.0, 4.0)];
        let asked = Asked::new(&gutters, None, room, outer);
        let screen = Screen::plain();
        let mut lines = Place::new();
        assert!(!lines.same(&asked, &screen), "nothing painted");
        lines.keep(&asked, screen.clone());
        assert!(lines.same(&asked, &screen), "as painted");
        let moved = [Rect::new(1.0, 2.0, 3.0, 5.0)];
        let other = Asked::new(&moved, None, room, outer);
        assert!(!lines.same(&other, &screen), "a different gutter");
        let mut scaled = screen.clone();
        scaled.scale = 2.0;
        assert!(!lines.same(&asked, &scaled), "a different screen");
        lines.clear();
        assert!(!lines.same(&asked, &screen), "cleared");
    }
}
