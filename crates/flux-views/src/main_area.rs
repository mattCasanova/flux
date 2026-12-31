use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{GridSize, Padding, PaneHeights, Point, Rect};
use flux_mux::{Axis, Divider, DividerMove, Gap, Mux, NoSplit, PaneId, Tab};

use crate::constants::{LINE, PANE_EDGE_SLACK};
use crate::frames::{BoxMenu, MenuStands};
use crate::hit::Hit;
use crate::menu::MenuView;
use crate::pane::{self, BlockSpot, PaneView};
use crate::pane_spot::{OutputSpot, PaneSpot};
use crate::settings_page::{self, SettingsPage};
use crate::view::{Context, View};

// Beside the sidebar: the panes of the tab in front, as the old Flux
// drew them. The panes share the room inside the settings' padding
// (`[window] padding_horizontal` and `padding_vertical`), which the
// old Flux kept round all its panes together and never inside one:
// two panes are a gap apart and no more. Each pane shows its shell's
// frame. A line runs down the middle of each gap, and the pane in
// focus is outlined while there is another to tell it from; both
// go on through the padding to the main area's own edge. A point
// inside a pane hits that pane, one in a gap hits the gap, and one
// in the padding hits nothing. A gap can be dragged, as in the old
// Flux: a press on it takes hold, and until it is let go the gap
// follows the pointer, as far as leaves each pane its floor, which
// is so many of the terminal's cells: `cell` is one's size.
//
// Every `room` below is the panes' room, which `panes_room` alone
// works out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainArea {
    padding: Padding,
    held: Option<Divider>,
}

// What a pane's shell is told of the pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSize {
    pub pane: PaneId,
    pub grid: GridSize,
    pub heights: PaneHeights,
}

impl MainArea {
    #[must_use]
    pub const fn new(padding: Padding) -> Self {
        Self {
            padding,
            held: None,
        }
    }

    pub const fn set_padding(&mut self, padding: Padding) {
        self.padding = padding;
    }

    #[must_use]
    pub const fn padding(&self) -> Padding {
        self.padding
    }

    // The room the panes share, the main area being `bounds`: what
    // is drawn, what a press lands on and what each shell is told
    // all come from this, so they cannot disagree.
    pub(crate) const fn panes_room(&self, bounds: Rect) -> Rect {
        bounds.inset(self.padding)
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

    // How many cells each pane of `tab` holds, and the heights it is laid
    // out by, its panes lying in `room`, from the places they are drawn
    // in.
    #[must_use]
    pub fn pane_sizes(tab: &Tab, room: Rect, cell: CellSize) -> Vec<PaneSize> {
        tab.places(room)
            .into_iter()
            .map(|(pane, place)| PaneSize {
                pane,
                grid: pane::grid_size(place, cell),
                heights: pane::heights(place, cell),
            })
            .collect()
    }

    fn typed_at(&self, bounds: Rect, context: Context<'_>) -> Option<(PaneId, Rect)> {
        let typed_at = context.has_keyboard?;
        let places = context.tabs.current_tab()?.places(self.panes_room(bounds));
        places.into_iter().find(|(id, _)| *id == typed_at)
    }

    // Where the caret of the pane that has the keyboard is, where that is in
    // its box: where a program has its own is not said.
    pub(crate) fn caret_area(&self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        if let Some(page) = page(context) {
            return page.caret_area(bounds, context);
        }
        let (id, place) = self.typed_at(bounds, context)?;
        pane_view(id, context)?.caret_area(place, context)
    }

    // A pane of the tab in front as it is drawn, and where.
    fn drawn<'a>(
        &self,
        bounds: Rect,
        pane: PaneId,
        context: Context<'a>,
    ) -> Option<(PaneView<'a>, Rect)> {
        let places = context.tabs.current_tab()?.places(self.panes_room(bounds));
        let (_, place) = places.into_iter().find(|(id, _)| *id == pane)?;
        Some((pane_view(pane, context)?, place))
    }

    pub(crate) fn spot(
        &self,
        bounds: Rect,
        (pane, at): (PaneId, Point),
        context: Context<'_>,
    ) -> Option<PaneSpot> {
        let (view, place) = self.drawn(bounds, pane, context)?;
        Some(view.spot(place, at, context))
    }

    pub(crate) fn output_spot(
        &self,
        bounds: Rect,
        (pane, at): (PaneId, Point),
        context: Context<'_>,
    ) -> Option<OutputSpot> {
        let (view, place) = self.drawn(bounds, pane, context)?;
        Some(view.output_spot(place, at, context))
    }

    pub(crate) fn block_at(
        &self,
        bounds: Rect,
        (pane, at): (PaneId, Point),
        context: Context<'_>,
    ) -> Option<BlockSpot> {
        let (view, place) = self.drawn(bounds, pane, context)?;
        view.block_at(place, at, context)
    }

    pub(crate) fn box_byte(
        &self,
        bounds: Rect,
        (pane, at): (PaneId, Point),
        context: Context<'_>,
    ) -> Option<usize> {
        let (view, place) = self.drawn(bounds, pane, context)?;
        view.box_byte(place, at, context)
    }

    // The menu open over the pane that has the keyboard, or the list open on
    // the settings page, for whoever draws what lies over all the panes.
    pub(crate) fn menu<'a>(&self, bounds: Rect, context: Context<'a>) -> Option<MenuView<'a>> {
        if let Some(page) = page(context) {
            return page.list(bounds, context.text);
        }
        let (id, pane) = self.typed_at(bounds, context)?;
        let BoxMenu { open, at } = context.frames.menu(id)?;
        let view = pane_view(id, context)?;
        let anchor = match at {
            MenuStands::AtTheWord(byte) => view.up_to_the_caret(pane, byte, context)?,
            MenuStands::OverTheBox => view.box_place(pane, context)?,
        };
        Some(MenuView { open, anchor, pane })
    }

    // How many rows a settings page shows at once, the main area being
    // `bounds`.
    pub(crate) fn page_rows_that_fit(bounds: Rect, context: Context<'_>) -> usize {
        settings_page::rows_that_fit(bounds, context.text)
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

// The settings page, where the tab in front is its: it has the whole main
// area, with no padding round it, and no pane is drawn or hit there.
fn page(context: Context<'_>) -> Option<SettingsPage<'_>> {
    let pane = context.tabs.current_tab()?.focus();
    context.frames.page(pane).map(SettingsPage)
}

fn pane_view(id: PaneId, context: Context<'_>) -> Option<PaneView<'_>> {
    let frame = context.frames.frame(id)?;
    Some(PaneView {
        id: Some(id),
        frame,
        typed_at: context.has_keyboard == Some(id),
        running_since: context.frames.running_since(id),
        input_box: context.frames.input_box(id),
    })
}

impl View for MainArea {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.background);
        if let Some(page) = page(context) {
            return page.draw(bounds, context, list);
        }
        let Some(tab) = context.tabs.current_tab() else {
            return;
        };
        let room = self.panes_room(bounds);
        for (id, place) in tab.places(room) {
            // A pane there is no frame for is left empty: `Frames`
            // says whose that is to report.
            if let Some(pane) = pane_view(id, context) {
                pane.draw(place, context, list);
            }
        }
        let gaps = tab.gaps(room);
        for gap in &gaps {
            list.rect(line_in(*gap, room, bounds), context.theme.ui.divider);
        }
        let Some(gap) = gaps.first() else {
            return;
        };
        let Some(pane) = tab.focus_place(room) else {
            log::error!(
                "the pane in focus, {:?}, has no place in its tab: no outline is drawn",
                tab.focus()
            );
            return;
        };
        let thick = gap.rect.size.width.min(gap.rect.size.height);
        for side in outline(pane, thick, room, bounds) {
            list.rect(side, context.theme.ui.pane_accent);
        }
    }

    // A gap, else a pane, anywhere inside it. No point is in both,
    // and one in the padding is in neither, as in the old Flux.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        if let Some(page) = page(context) {
            return page.hit(bounds, context, at);
        }
        let tab = context.tabs.current_tab()?;
        let room = self.panes_room(bounds);
        tab.divider_at(at, room).map(Hit::Gap).or_else(|| {
            tab.places(room)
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

fn at_edge(side: f32, edge: f32) -> bool {
    (side - edge).abs() < PANE_EDGE_SLACK
}

// An end of a gap's line: one at an edge of the panes' room goes on
// through the padding to the same edge of the main area, as the
// outline does.
fn reach(end: f32, room: f32, outer: f32) -> f32 {
    if at_edge(end, room) { outer } else { end }
}

fn line_in(gap: Gap, room: Rect, outer: Rect) -> Rect {
    let Rect { origin, size } = gap.rect;
    match gap.axis {
        Axis::Across => {
            let top = reach(origin.y, room.origin.y, outer.origin.y);
            let bottom = reach(gap.rect.bottom(), room.bottom(), outer.bottom());
            Rect::new(origin.x + middle(size.width), top, LINE, bottom - top)
        }
        Axis::Down => {
            let left = reach(origin.x, room.origin.x, outer.origin.x);
            let right = reach(gap.rect.right(), room.right(), outer.right());
            Rect::new(left, origin.y + middle(size.height), right - left, LINE)
        }
    }
}

// The four sides of the line round the pane in focus: top, bottom,
// left, right. Where the pane meets another, the side runs down the
// middle of the gap between them, over that gap's line; where it is
// at the edge of the panes' room, the side is on the same edge of
// `outer`, the main area: the padding is inside the outline.
fn outline(pane: Rect, gap: f32, room: Rect, outer: Rect) -> [Rect; 4] {
    let before = gap - middle(gap);
    let after = middle(gap) + LINE;
    let left = if at_edge(pane.origin.x, room.origin.x) {
        outer.origin.x
    } else {
        pane.origin.x - before
    };
    let top = if at_edge(pane.origin.y, room.origin.y) {
        outer.origin.y
    } else {
        pane.origin.y - before
    };
    let right = if at_edge(pane.right(), room.right()) {
        outer.right()
    } else {
        pane.right() + after
    };
    let bottom = if at_edge(pane.bottom(), room.bottom()) {
        outer.bottom()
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
