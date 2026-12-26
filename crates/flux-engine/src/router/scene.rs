use std::time::Instant;

use flux_drawlist::DrawList;
use flux_math::{Point, Rect};
use flux_mux::PaneId;
use flux_views::{Context, Hit, OutputSpot, PaneSpot, Root, View as _};

use super::{State, keys, pointer};
use crate::handed::Handed;

pub(super) fn draw_list(state: &State, handed: Handed<'_>) -> DrawList {
    let mut list = DrawList::new();
    root(state).draw(bounds(state), context(state, handed), &mut list);
    list
}

// From the layout a draw uses, so a click lands on what is drawn.
pub(super) fn hit(state: &State, handed: Handed<'_>, at: Point) -> Option<Hit> {
    root(state).hit(bounds(state), context(state, handed), at)
}

pub(super) fn on_the_sidebar(state: &State, at: Point, now: Instant) -> bool {
    root(state).sidebar_reaches(bounds(state), at, now)
}

// Where the panes lie on screen, which is the views' to say.
pub(super) fn panes_room(state: &State) -> Rect {
    root(state).panes_room(bounds(state))
}

// Where in a pane of the tab in front a point is.
pub(super) fn spot(state: &State, handed: Handed<'_>, on: (PaneId, Point)) -> Option<PaneSpot> {
    root(state).spot(bounds(state), on, context(state, handed))
}

pub(super) fn output_spot(
    state: &State,
    handed: Handed<'_>,
    on: (PaneId, Point),
) -> Option<OutputSpot> {
    root(state).output_spot(bounds(state), on, context(state, handed))
}

pub(super) fn box_byte(state: &State, handed: Handed<'_>, on: (PaneId, Point)) -> Option<usize> {
    root(state).box_byte(bounds(state), on, context(state, handed))
}

// Of the menu that is open, if one is, with room for it.
pub(super) fn menu_rows_in_view(state: &State, handed: Handed<'_>) -> Option<usize> {
    root(state).menu_rows_in_view(bounds(state), context(state, handed))
}

// How many rows the settings page shows at once.
pub(super) fn page_rows_that_fit(state: &State, handed: Handed<'_>) -> usize {
    root(state).page_rows_that_fit(bounds(state), context(state, handed))
}

// Where the caret of whatever has the keys is drawn, if anything
// has them.
pub(super) fn caret_area(state: &State, handed: Handed<'_>) -> Option<Rect> {
    root(state).caret_area(bounds(state), context(state, handed))
}

// Built for one draw or one hit: it holds nothing of its own.
const fn root(state: &State) -> Root<'_> {
    Root {
        sidebar: &state.sidebar,
        main_area: &state.main_area,
        window_buttons_width: state.window.buttons_width,
        has_foot: state.footer.show,
    }
}

fn context<'a>(state: &'a State, handed: Handed<'a>) -> Context<'a> {
    Context {
        theme: &state.theme,
        now: handed.now,
        pointer: pointer::free_pointer(state),
        keymap: &state.keymap,
        text: handed.text,
        tabs: &state.mux,
        home: state.home.as_deref(),
        frames: &state.contents,
        terminal: state.contents.terminal(),
        has_keyboard: keys::has_keyboard(state),
        notice: state.notices.current(handed.now),
    }
}

const fn bounds(state: &State) -> Rect {
    Rect {
        origin: Point::new(0.0, 0.0),
        size: state.window.size,
    }
}
