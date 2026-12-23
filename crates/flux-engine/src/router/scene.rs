use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_math::{Point, Rect};
use flux_views::{Context, Hit, Root, View as _};

use super::{State, keys, pointer};
use crate::handed::Handed;

pub(super) fn draw_list(state: &State, handed: Handed<'_>) -> DrawList {
    let mut list = DrawList::new();
    let context = Context {
        notice: state.notices.current(handed.now),
        ..context(state, handed.text)
    };
    root(state).draw(bounds(state), context, &mut list);
    list
}

// From the layout a draw uses, so a click lands on what is drawn.
pub(super) fn hit(state: &State, text: &dyn Measure, at: Point) -> Option<Hit> {
    root(state).hit(bounds(state), context(state, text), at)
}

// Where the panes lie on screen, which is the views' to say.
pub(super) fn panes_room(state: &State) -> Rect {
    root(state).panes_room(bounds(state))
}

// Where the caret of whatever has the keys is drawn, if anything
// has them.
pub(super) fn caret_area(state: &State, text: &dyn Measure) -> Option<Rect> {
    root(state).caret_area(bounds(state), context(state, text))
}

// Built for one draw or one hit: it holds nothing of its own.
const fn root(state: &State) -> Root<'_> {
    Root {
        sidebar: &state.sidebar,
        main_area: &state.main_area,
        window_buttons_width: state.window.buttons_width,
    }
}

fn context<'a>(state: &'a State, text: &'a dyn Measure) -> Context<'a> {
    Context {
        theme: &state.theme,
        pointer: pointer::free_pointer(state),
        keymap: &state.keymap,
        text,
        tabs: &state.mux,
        home: state.home.as_deref(),
        frames: &state.contents,
        terminal: state.contents.terminal(),
        typing_in: keys::typing_in(state),
        window_has_keyboard: state.window_has_keyboard,
        // Only a draw shows it, and a draw knows the moment.
        notice: None,
    }
}

const fn bounds(state: &State) -> Rect {
    Rect {
        origin: Point::new(0.0, 0.0),
        size: state.window.size,
    }
}
