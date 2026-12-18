//! Which input bar a point is on. The bars are the children. The
//! last one drawn is the one in front. The space between them
//! answers nothing.

use super::{BarMeasure, InputBar};
use crate::renderer::Renderer;
use flux_types::{Node, Rect};

/// The cells of every bar, and where each bar sits.
pub(crate) struct Bars {
    /// Their cells, painted over the panes.
    pub(crate) instances: Vec<crate::core::CellInstance>,
    /// Each bar's box, in the order they were drawn.
    rects: Vec<Rect>,
}

impl Bars {
    /// Empty, with room for a few bars' cells.
    pub(crate) fn new() -> Self {
        Self {
            instances: Vec::with_capacity(64),
            rects: Vec::new(),
        }
    }

    /// Remember where the bars drawn this time sit.
    pub(super) fn place(&mut self, instances: Vec<crate::core::CellInstance>, rects: Vec<Rect>) {
        self.instances = instances;
        self.rects = rects;
    }
}

/// What of the input bars a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputBarHit {
    /// One pane's bar, in the order the bars were drawn. The last
    /// listed is the one in front.
    Bar(usize),
}

impl Renderer {
    /// Which input bar (`x`, `y`), in pixels, is over.
    ///
    /// Each bar is one view. Its left and top edges count, and its
    /// right and bottom edges do not. Where two bars overlap, the
    /// one drawn later answers. Nothing is there between them, or
    /// when no bar is up. A press is not taken here: a click still
    /// reaches whatever is under the bar.
    #[must_use]
    pub fn input_bar_hit(&self, x: f32, y: f32) -> Option<InputBarHit> {
        let area = bounds(&self.input_bars.rects)?;
        input_tree(area, &self.input_bars.rects).hit(x, y).copied()
    }
}

/// The box `bar` is drawn in.
pub(super) fn rect(bar: &InputBar, measure: BarMeasure) -> Rect {
    let lines = bar.text.split('\n').count().max(1);
    Rect::new(
        bar.origin[0],
        bar.origin[1],
        bar.width.max(0.0),
        measure.height(lines),
    )
}

/// The bars as children of the box around all of them. That box
/// answers nothing. The last bar is the one in front.
fn input_tree(area: Rect, bars: &[Rect]) -> Node<InputBarHit> {
    let mut root = Node::new(area, None);
    for (index, bar) in bars.iter().enumerate() {
        let local = Rect::new(bar.x - area.x, bar.y - area.y, bar.width, bar.height);
        root.push(Node::new(local, Some(InputBarHit::Bar(index))));
    }
    root
}

/// The box around every bar. None when there are none.
fn bounds(bars: &[Rect]) -> Option<Rect> {
    let mut bars = bars.iter().copied();
    let first = bars.next()?;
    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (first.x + first.width, first.y + first.height);
    for bar in bars {
        left = left.min(bar.x);
        top = top.min(bar.y);
        right = right.max(bar.x + bar.width);
        bottom = bottom.max(bar.y + bar.height);
    }
    Some(Rect::new(
        left,
        top,
        (right - left).max(0.0),
        (bottom - top).max(0.0),
    ))
}

#[cfg(test)]
mod tests {
    use super::{bounds, input_tree};
    use crate::ui::input_bar::InputBarHit;
    use flux_types::Rect;

    /// The later bar is in front where they overlap. A bar's left
    /// and top count. The gap between two bars answers nobody.
    #[test]
    fn the_later_bar_is_in_front() {
        let bars = [
            Rect::new(10.0, 10.0, 40.0, 20.0),
            Rect::new(30.0, 20.0, 40.0, 20.0),
        ];
        let area = bounds(&bars).expect("two bars");
        let tree = input_tree(area, &bars);
        let points = [
            (10.0, 10.0),
            (49.0, 29.0),
            (69.0, 39.0),
            (70.0, 30.0),
            (20.0, 30.0),
            (9.0, 15.0),
        ];
        let mut got = Vec::new();
        for (x, y) in points {
            got.push(tree.hit(x, y).copied());
        }
        assert_eq!(
            got,
            [
                Some(InputBarHit::Bar(0)),
                Some(InputBarHit::Bar(1)),
                Some(InputBarHit::Bar(1)),
                None,
                None,
                None,
            ]
        );
    }
}
