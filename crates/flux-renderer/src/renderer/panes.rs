//! The panes the renderer knows of, and the frames round them: the
//! dividers between split panes and the border of the focused one.

use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::Span;
use flux_types::{Color, Rect};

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

impl Renderer {
    /// The empty band among `pane_id`'s rows, as of its last
    /// `set_pane_grid` (none before it is drawn). The app's pixel→cell
    /// mapping goes by it so clicks land on the rows shown.
    pub fn pane_gap(&self, pane_id: u64) -> flux_types::Gap {
        self.pane_gaps
            .get(&pane_id)
            .copied()
            .unwrap_or(flux_types::Gap::NONE)
    }

    /// Forget every pane and every changes column (tab switch): the
    /// new tab's panes repaint from scratch and nothing from the old
    /// tab lingers, its hits included.
    pub fn clear_panes(&mut self) {
        self.pane_instances.clear();
        self.pane_gaps.clear();
        self.pane_scrollbars.clear();
        self.changes.clear();
        self.frame_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Forget a pane that closed, and the changes column of a surface
    /// of that id.
    pub fn remove_pane(&mut self, pane_id: u64) {
        self.pane_instances.remove(&pane_id);
        self.pane_gaps.remove(&pane_id);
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
    /// window's edge — the padding there is inside the border.
    pub fn set_pane_frames(
        &mut self,
        gutters: &[Rect],
        focused: Option<Rect>,
        room: Rect,
        outer: Rect,
    ) {
        let solid = |r: Rect, c: Color| CellInstance::solid([r.x, r.y], [r.width, r.height], c);
        self.frame_instances.clear();
        for gutter in gutters {
            let line = divider_line(*gutter, room, outer);
            self.frame_instances.push(solid(line, self.ui.divider));
        }
        if let Some(focused) = focused
            && let Some(gutter) = gutters.first()
        {
            let line = self.ui_scale.round().max(1.0);
            let gap = gutter.width.min(gutter.height);
            for side in focus_border(focused, gap, line, room, outer) {
                self.frame_instances.push(solid(side, self.ui.pane_accent));
            }
        }
        self.rebuild_combined_buffer();
    }
}
