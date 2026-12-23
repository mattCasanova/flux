use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect};
use flux_mux::{Axis, Divider, DividerMove, Gap, Mux, NoSplit, PaneId, Tab};

use crate::constants::{LINE, PANE_EDGE_SLACK};
use crate::hit::Hit;
use crate::pane::{self, PaneView};
use crate::view::{Context, View};

// Beside the sidebar: the panes of the tab in front, as the old Flux
// drew them. Each pane shows its shell's frame. A line runs down the
// middle of each gap, and the pane in focus is outlined while there
// is another to tell it from. A point inside a pane hits that pane,
// and one in a gap hits the gap. A gap can be dragged, as in the old
// Flux: a press on it takes hold, and until it is let go the gap
// follows the pointer, as far as leaves each pane its floor, which
// is so many of the terminal's cells: `cell` is one's size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MainArea {
    held: Option<Divider>,
}

impl MainArea {
    #[must_use]
    pub const fn new() -> Self {
        Self { held: None }
    }

    // The pane in focus is split, the panes lying in `room`, if
    // that leaves each half a pane's floor.
    pub fn split(
        axis: Axis,
        room: Rect,
        cell: CellSize,
        tabs: &mut Mux,
    ) -> Result<PaneId, NoSplit> {
        tabs.split(axis, room, pane::floor(cell))
    }

    // How many cells each pane of `tab` holds, its panes lying in
    // `room`, from the places they are drawn in: what each pane's
    // shell is to be told.
    #[must_use]
    pub fn grid_sizes(tab: &Tab, room: Rect, cell: CellSize) -> Vec<(PaneId, GridSize)> {
        tab.places(room)
            .into_iter()
            .map(|(id, place)| (id, pane::grid_size(place, cell)))
            .collect()
    }

    pub const fn take_hold(&mut self, gap: Divider) {
        self.held = Some(gap);
    }

    // While it does, no move is anything else's.
    #[must_use]
    pub const fn holds_pointer(&self) -> bool {
        self.held.is_some()
    }

    // Which way the gap held moves.
    #[must_use]
    pub const fn held_axis(&self) -> Option<Axis> {
        match self.held {
            Some(gap) => Some(gap.axis()),
            None => None,
        }
    }

    // The gap held goes to `to`, the panes lying in `room`. True when
    // it moved. A gap that is no longer there (its tab left the
    // front, or a pane beside it closed) is let go.
    pub fn drag(&mut self, to: Point, room: Rect, cell: CellSize, tabs: &mut Mux) -> bool {
        let Some(held) = self.held else {
            return false;
        };
        match tabs.move_divider(held, to, room, pane::floor(cell)) {
            DividerMove::Moved => true,
            DividerMove::Stayed => false,
            DividerMove::Gone => {
                log::debug!("the gap held is gone: let go");
                self.held = None;
                false
            }
        }
    }

    // True when a gap was held.
    pub const fn let_go(&mut self) -> bool {
        self.held.take().is_some()
    }
}

impl View for MainArea {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.background);
        let Some(tab) = context.tabs.current_tab() else {
            return;
        };
        for (id, place) in tab.places(bounds) {
            // A pane there is no frame for is left empty: `Frames`
            // says whose that is to report.
            if let Some(frame) = context.frames.frame(id) {
                PaneView { frame }.draw(place, context, list);
            }
        }
        let gaps = tab.gaps(bounds);
        for gap in &gaps {
            list.rect(line_in(*gap), context.theme.ui.divider);
        }
        let Some(gap) = gaps.first() else {
            return;
        };
        let Some(pane) = tab.focus_place(bounds) else {
            log::error!(
                "the pane in focus, {:?}, has no place in its tab: no outline is drawn",
                tab.focus()
            );
            return;
        };
        let thick = gap.rect.size.width.min(gap.rect.size.height);
        for side in outline(pane, thick, bounds) {
            list.rect(side, context.theme.ui.pane_accent);
        }
    }

    // A gap, else a pane, anywhere inside it. No point is in both.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let tab = context.tabs.current_tab()?;
        tab.divider_at(at, bounds).map(Hit::Gap).or_else(|| {
            tab.places(bounds)
                .into_iter()
                .find(|(_, place)| place.contains(at))
                .map(|(id, _)| Hit::Pane(id))
        })
    }
}

// How far into a gap its line starts: the middle, on a whole point.
fn middle(gap: f32) -> f32 {
    ((gap - LINE) / 2.0).floor()
}

fn line_in(gap: Gap) -> Rect {
    let Rect { origin, size } = gap.rect;
    match gap.axis {
        Axis::Across => Rect::new(origin.x + middle(size.width), origin.y, LINE, size.height),
        Axis::Down => Rect::new(origin.x, origin.y + middle(size.height), size.width, LINE),
    }
}

// The four sides of the line round the pane in focus: top, bottom,
// left, right. Where the pane meets another, the side runs down the
// middle of the gap between them, over that gap's line; where it is
// at the edge of the room, the side is on that edge.
fn outline(pane: Rect, gap: f32, room: Rect) -> [Rect; 4] {
    let before = gap - middle(gap);
    let after = middle(gap) + LINE;
    let at_edge = |side: f32, edge: f32| (side - edge).abs() < PANE_EDGE_SLACK;
    let left = if at_edge(pane.origin.x, room.origin.x) {
        room.origin.x
    } else {
        pane.origin.x - before
    };
    let top = if at_edge(pane.origin.y, room.origin.y) {
        room.origin.y
    } else {
        pane.origin.y - before
    };
    let right = if at_edge(pane.right(), room.right()) {
        room.right()
    } else {
        pane.right() + after
    };
    let bottom = if at_edge(pane.bottom(), room.bottom()) {
        room.bottom()
    } else {
        pane.bottom() + after
    };
    let (wide, tall) = (right - left, bottom - top);
    [
        Rect::new(left, top, wide, LINE),
        Rect::new(left, bottom - LINE, wide, LINE),
        Rect::new(left, top, LINE, tall),
        Rect::new(right - LINE, top, LINE, tall),
    ]
}
