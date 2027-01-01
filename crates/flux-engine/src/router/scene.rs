use flux_drawlist::DrawList;
use flux_math::{Point, Rect};
use flux_mux::PaneId;
use flux_views::{BlockSpot, Context, Hit, OutputSpot, PaneSpot, Root, Sidebar, View as _};

use super::{State, blink, foot, keys, over, pointer};
use crate::handed::Handed;

pub(super) fn draw_list(state: &State, handed: Handed<'_>) -> DrawList {
    let mut list = DrawList::new();
    root(state, handed).draw(bounds(state), context(state, handed), &mut list);
    list
}

// From the layout a draw uses, so a click lands on what is drawn.
pub(super) fn hit(state: &State, handed: Handed<'_>, at: Point) -> Option<Hit> {
    root(state, handed).hit(bounds(state), context(state, handed), at)
}

pub(super) fn on_the_sidebar(state: &State, handed: Handed<'_>, at: Point) -> bool {
    root(state, handed).sidebar_reaches(bounds(state), at, handed.now)
}

// Where the panes lie on screen, which is the views' to say.
pub(super) fn panes_room(state: &State, handed: Handed<'_>) -> Rect {
    root(state, handed).panes_room(bounds(state))
}

// Where in a pane of the tab in front a point is.
pub(super) fn spot(state: &State, handed: Handed<'_>, on: (PaneId, Point)) -> Option<PaneSpot> {
    root(state, handed).spot(bounds(state), on, context(state, handed))
}

pub(super) fn output_spot(
    state: &State,
    handed: Handed<'_>,
    on: (PaneId, Point),
) -> Option<OutputSpot> {
    root(state, handed).output_spot(bounds(state), on, context(state, handed))
}

// The block a point of a pane is on, and its header's button.
pub(super) fn block_at(
    state: &State,
    handed: Handed<'_>,
    on: (PaneId, Point),
) -> Option<BlockSpot> {
    root(state, handed).block_at(bounds(state), on, context(state, handed))
}

pub(super) fn box_byte(state: &State, handed: Handed<'_>, on: (PaneId, Point)) -> Option<usize> {
    root(state, handed).box_byte(bounds(state), on, context(state, handed))
}

// Where the button that opens a tab's menu is, by the tab's number in the
// mux: what the menu hangs from.
pub(super) fn more_button(state: &State, handed: Handed<'_>, tab: usize) -> Option<Rect> {
    root(state, handed).more_button(bounds(state), context(state, handed), tab)
}

// Of the menu that is open, if one is, with room for it.
pub(super) fn menu_rows_in_view(state: &State, handed: Handed<'_>) -> Option<usize> {
    root(state, handed).menu_rows_in_view(bounds(state), context(state, handed))
}

// Of the list that lies over the whole window, if one does, with room for it.
pub(super) fn over_rows_in_view(state: &State, handed: Handed<'_>) -> Option<usize> {
    root(state, handed).over_rows_in_view(bounds(state), context(state, handed))
}

// How many rows the settings page shows at once.
pub(super) fn page_rows_that_fit(state: &State, handed: Handed<'_>) -> usize {
    root(state, handed).page_rows_that_fit(bounds(state), context(state, handed))
}

// The old Flux's: the window is called as the tab in front is, in its
// row. None with no tab, which is a window about to close.
pub(super) fn window_title(state: &State) -> Option<String> {
    let tab = state.mux.current_tab()?;
    Some(Sidebar::tab_name(
        tab,
        &state.contents,
        state.home.as_deref(),
    ))
}

// Where the caret of whatever has the keys is drawn, if anything
// has them.
pub(super) fn caret_area(state: &State, handed: Handed<'_>) -> Option<Rect> {
    root(state, handed).caret_area(bounds(state), context(state, handed))
}

// Built for one draw or one hit: it holds nothing of its own.
fn root<'a>(state: &'a State, handed: Handed<'_>) -> Root<'a> {
    Root {
        sidebar: &state.sidebar,
        main_area: &state.main_area,
        window_buttons_width: state.window.buttons_width,
        foot_is: foot::is(state),
        zoom: handed.zoom,
    }
}

fn context<'a>(state: &'a State, handed: Handed<'a>) -> Context<'a> {
    Context {
        theme: over::theme(state),
        now: handed.now,
        pointer: pointer::free_pointer(state),
        keymap: &state.keymap,
        text: handed.text,
        tabs: &state.mux,
        home: state.home.as_deref(),
        frames: &state.contents,
        terminal: state.contents.terminal(),
        has_keyboard: keys::has_keyboard(state),
        cursor_is_on: blink::is_on(state, handed.now),
        notice: state.notices.current(handed.now),
        over: state.over.shown(),
    }
}

const fn bounds(state: &State) -> Rect {
    Rect {
        origin: Point::new(0.0, 0.0),
        size: state.window.size,
    }
}
