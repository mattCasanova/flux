//! The panes the renderer knows of, and the frames round them: the
//! dividers between split panes and the border of the focused one.

use std::collections::HashMap;

use super::frames::{FrameHit, FrameSide};
use super::tree;
use crate::renderer::{CursorStyle, Renderer};
use crate::ui::kit::{Screen, Span};
use flux_types::{Color, Gap, Node, PaneView, Rect, TerminalGrid, num};

/// No cell is this color. A pane that does not decide the window's
/// padding paints every cell, so none is skipped as the padding.
pub(crate) const UNUSED_CLEAR: Color = Color::new(-1.0, -1.0, -1.0, 0.0);

/// Where a line `thick` pixels wide starts in a gutter `gap` wide to
/// lie down its middle, on whole pixels: a divider and the side of
/// the focused pane's border there must be the same pixels.
fn middle(gap: f32, thick: f32) -> f32 {
    ((gap - thick) * 0.5).floor()
}

/// `span` along one axis, with each end that is at an edge of the
/// room taken on to the same edge of `outer`: through the padding,
/// as the border goes.
fn reach(span: Span, room: Span, outer: Span) -> Span {
    let from = if (span.from - room.from).abs() < 1.0 {
        outer.from
    } else {
        span.from
    };
    let to = if (span.to - room.to).abs() < 1.0 {
        outer.to
    } else {
        span.to
    };
    Span::new(from, to)
}

/// The divider of gutter `g`: a 1px line centered in it.
fn divider_line(g: Rect, room: Rect, outer: Rect) -> Rect {
    if g.width < g.height {
        let Span { from: top, to } = reach(Span::down(g), Span::down(room), Span::down(outer));
        Rect::new(g.x + middle(g.width, 1.0), top, 1.0, to - top)
    } else {
        let Span { from: left, to } =
            reach(Span::across(g), Span::across(room), Span::across(outer));
        Rect::new(left, g.y + middle(g.height, 1.0), to - left, 1.0)
    }
}

/// The four sides of the border round the focused pane `f`, each
/// `line` pixels thick. A side next to another pane lies on the
/// divider between them (a gutter is `gap` pixels wide); a side at
/// the room's edge goes to the outer edge.
fn focus_border(f: Rect, gap: f32, line: f32, room: Rect, outer: Rect) -> [Rect; 4] {
    let before = gap - middle(gap, 1.0);
    let after = middle(gap, 1.0) + line;
    let at_edge = |pane: f32, edge: f32| (pane - edge).abs() < 1.0;
    let left = if at_edge(f.x, room.x) {
        outer.x
    } else {
        f.x - before
    };
    let top = if at_edge(f.y, room.y) {
        outer.y
    } else {
        f.y - before
    };
    let right = if at_edge(f.x + f.width, room.x + room.width) {
        outer.x + outer.width
    } else {
        f.x + f.width + after
    };
    let bottom = if at_edge(f.y + f.height, room.y + room.height) {
        outer.y + outer.height
    } else {
        f.y + f.height + after
    };
    let (wide, tall) = (right - left, bottom - top);
    [
        Rect::new(left, top, wide, line),
        Rect::new(left, bottom - line, wide, line),
        Rect::new(left, top, line, tall),
        Rect::new(right - line, top, line, tall),
    ]
}

/// Where each pane's grid was drawn, and the empty band among its
/// rows. The last grid noted is the one in front.
pub(crate) struct Places {
    gaps: HashMap<u64, Gap>,
    /// Draw order. The last is in front.
    boxes: Vec<(u64, Rect)>,
    /// What each pane was last painted from. Dropped when the pane
    /// goes, and cleared when the glyphs go stale.
    kept: HashMap<u64, Kept>,
}

/// What one painting of a pane was asked to show.
#[derive(Debug)]
pub(crate) struct Asked<'a> {
    grid: &'a TerminalGrid,
    view: PaneView,
    cursor_on: bool,
    style: CursorStyle,
    baseline: f32,
    clear: Color,
    pad: f32,
}

/// What one pane was painted from.
struct Kept {
    grid: TerminalGrid,
    view: PaneView,
    cursor_on: bool,
    style: CursorStyle,
    baseline: u32,
    clear: Color,
    pad: u32,
    screen: Screen,
}

impl Places {
    /// No pane drawn.
    pub(crate) fn new() -> Self {
        Self {
            gaps: HashMap::new(),
            boxes: Vec::new(),
            kept: HashMap::new(),
        }
    }

    /// The glyphs are stale: paint every pane again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept.clear();
    }

    /// Whether `id` was painted from `asked` on `screen`.
    pub(crate) fn same(&self, id: u64, asked: &Asked<'_>, screen: &Screen) -> bool {
        let Some(kept) = self.kept.get(&id) else {
            return false;
        };
        let paint = (
            kept.cursor_on,
            kept.style,
            kept.baseline,
            kept.pad,
            kept.clear,
        );
        let ask = (
            asked.cursor_on,
            asked.style,
            asked.baseline.to_bits(),
            asked.pad.to_bits(),
            asked.clear,
        );
        kept.grid == *asked.grid
            && kept.view == asked.view
            && paint == ask
            && kept.screen == *screen
    }

    /// Remember this painting of `id`.
    pub(crate) fn keep(&mut self, id: u64, asked: &Asked<'_>, screen: Screen) {
        self.kept.insert(
            id,
            Kept {
                grid: asked.grid.clone(),
                view: asked.view,
                cursor_on: asked.cursor_on,
                style: asked.style,
                baseline: asked.baseline.to_bits(),
                clear: asked.clear,
                pad: asked.pad.to_bits(),
                screen,
            },
        );
    }

    /// The band among `pane_id`'s rows. None before that pane is drawn.
    pub(crate) fn gap(&self, pane_id: u64) -> Gap {
        match self.gaps.get(&pane_id) {
            Some(gap) => *gap,
            None => Gap::NONE,
        }
    }

    /// Remember `pane_id`'s band and the box its grid was drawn in.
    /// Noting it again moves that grid to the front.
    pub(crate) fn note(&mut self, pane_id: u64, gap: Gap, rect: Rect) {
        self.gaps.insert(pane_id, gap);
        self.boxes.retain(|(id, _)| *id != pane_id);
        self.boxes.push((pane_id, rect));
    }

    /// Forget every pane.
    pub(crate) fn clear(&mut self) {
        self.gaps.clear();
        self.boxes.clear();
        self.kept.clear();
    }

    /// Forget `pane_id`.
    pub(crate) fn remove(&mut self, pane_id: u64) {
        self.gaps.remove(&pane_id);
        self.boxes.retain(|(id, _)| *id != pane_id);
        self.kept.remove(&pane_id);
    }

    /// Which grid holds (`x`, `y`). The one drawn later, where two do.
    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<u64> {
        let area = cover(&self.boxes)?;
        pane_tree(area, &self.boxes).hit(x, y).copied()
    }
}

/// The box a grid of `cells` (columns, rows) is drawn in, from
/// `origin`, each cell `cell` (width, height).
pub(crate) const fn grid_box(origin: [f32; 2], cells: (usize, usize), cell: (f32, f32)) -> Rect {
    Rect::new(
        origin[0],
        origin[1],
        num::f32_from_usize(cells.0) * cell.0,
        num::f32_from_usize(cells.1) * cell.1,
    )
}

/// The grids as children of the box around all of them. That box
/// answers nothing. The last grid is the one in front.
fn pane_tree(area: Rect, panes: &[(u64, Rect)]) -> Node<u64> {
    tree::of(area, panes)
}

/// The box around every grid. None when there are none.
fn cover(panes: &[(u64, Rect)]) -> Option<Rect> {
    tree::cover(panes)
}

/// `index` as the name of a divider. One past what a `u16` holds is
/// logged: a window does not have that many splits.
fn divider_index(index: usize) -> u16 {
    match u16::try_from(index) {
        Ok(index) => index,
        Err(error) => {
            log::error!("divider {index} is not a hit ({error})");
            u16::MAX
        }
    }
}

impl Renderer {
    /// What a painting of `grid` at `view` is asked to show, beside
    /// the screen: the cursor, the padding color this pane paints
    /// against, and the padding the scrollbar uses.
    pub(crate) const fn pane_asked<'a>(&self, grid: &'a TerminalGrid, view: PaneView) -> Asked<'a> {
        let clear = if view.drives_clear_color {
            self.effective_clear_color
        } else {
            UNUSED_CLEAR
        };
        Asked {
            grid,
            view,
            cursor_on: self.cursor_on,
            style: self.cursor_style,
            baseline: self.atlas.baseline_offset,
            clear,
            pad: self.padding_x,
        }
    }

    /// The empty band among `pane_id`'s rows, as of its last
    /// `set_pane_grid` (none before it is drawn). The app's pixel→cell
    /// mapping goes by it so clicks land on the rows shown.
    pub fn pane_gap(&self, pane_id: u64) -> Gap {
        self.pane_gaps.gap(pane_id)
    }

    /// Which pane's grid (`x`, `y`), in pixels, is over.
    ///
    /// Each grid is one view. Its left and top edges count, and its
    /// right and bottom edges do not. Where two grids overlap, the
    /// one drawn later answers. Nothing is there between them, or
    /// when no pane is up. A press is not taken here.
    #[must_use]
    pub fn pane_hit(&self, x: f32, y: f32) -> Option<u64> {
        self.pane_gaps.hit(x, y)
    }

    /// Forget every pane and every changes column (tab switch): the
    /// new tab's panes repaint from scratch and nothing from the old
    /// tab lingers, its hits included.
    pub fn clear_panes(&mut self) {
        self.pane_instances.clear();
        self.pane_gaps.clear();
        self.pane_scrollbars.clear();
        self.changes.clear();
        self.frames.clear();
        self.rebuild_combined_buffer();
    }

    /// Forget a pane that closed, and the changes column of a surface
    /// of that id.
    pub fn remove_pane(&mut self, pane_id: u64) {
        self.pane_instances.remove(&pane_id);
        self.pane_gaps.remove(pane_id);
        self.pane_scrollbars.remove(&pane_id);
        self.changes.forget(pane_id);
        self.rebuild_combined_buffer();
    }

    /// Draw split dividers (`gutters`) and, when there is more than
    /// one pane, a border around the focused one. Where the pane
    /// meets another, the border runs down the middle of the gutter
    /// between them, over its divider line. Where it is at the edge
    /// of `room` (the space all the panes share) the border goes out
    /// to the same edge of `outer`: the titlebar, the sidebar, the
    /// window's edge — the padding there is inside the border. The
    /// same lines on the same screen send nothing again.
    pub fn set_pane_frames(
        &mut self,
        gutters: &[Rect],
        focused: Option<Rect>,
        room: Rect,
        outer: Rect,
    ) {
        let asked = super::frames::Asked::new(gutters, focused, room, outer);
        let screen = self.screen();
        if self.frames.same(&asked, &screen) {
            return;
        }
        self.frames.clear();
        for (index, gutter) in gutters.iter().enumerate() {
            let line = divider_line(*gutter, room, outer);
            self.frames.push(
                FrameHit::Divider(divider_index(index)),
                line,
                self.ui.divider,
            );
        }
        if let Some(focused) = focused
            && let Some(gutter) = gutters.first()
        {
            let thick = self.ui_scale.round().max(1.0);
            let gap = gutter.width.min(gutter.height);
            let sides = focus_border(focused, gap, thick, room, outer);
            let which = [
                FrameSide::Top,
                FrameSide::Bottom,
                FrameSide::Left,
                FrameSide::Right,
            ];
            for (side, rect) in which.into_iter().zip(sides) {
                self.frames
                    .push(FrameHit::Border(side), rect, self.ui.pane_accent);
            }
        }
        self.frames.keep(&asked, screen);
        self.rebuild_combined_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::{cover, pane_tree};
    use flux_types::Rect;

    /// The later grid is in front where they overlap. A grid's left
    /// and top count. The gap between two grids answers nobody.
    #[test]
    fn the_later_pane_is_in_front() {
        let panes = [
            (1, Rect::new(10.0, 10.0, 40.0, 20.0)),
            (2, Rect::new(30.0, 20.0, 40.0, 20.0)),
        ];
        let area = cover(&panes).expect("two panes");
        let tree = pane_tree(area, &panes);
        let seen = format!(
            "{:?} {:?} {:?} {:?} {:?} {:?}",
            tree.hit(10.0, 10.0).copied(),
            tree.hit(49.0, 29.0).copied(),
            tree.hit(69.0, 39.0).copied(),
            tree.hit(70.0, 30.0).copied(),
            tree.hit(20.0, 30.0).copied(),
            tree.hit(9.0, 15.0).copied(),
        );
        assert_eq!(seen, "Some(1) Some(2) Some(2) None None None");
    }

    /// A grid with no width holds nothing, not even its corner.
    #[test]
    fn a_pane_with_no_width_holds_nothing() {
        let panes = [(4, Rect::new(0.0, 0.0, 0.0, 10.0))];
        let area = cover(&panes).expect("a pane");
        assert_eq!(pane_tree(area, &panes).hit(0.0, 0.0).copied(), None);
    }
}
