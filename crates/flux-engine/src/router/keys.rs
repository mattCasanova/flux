use flux_input::{Composed, Composing, KeyInput, Press};
use flux_keys::{Action, KeyIs};
use flux_mux::{Mux, PaneId};
use flux_views::Sidebar;

use super::{State, actions, blink, editing, over};
use crate::contents::{Contents, pages};
use crate::handed::Handed;
use crate::typing::{Outcome, Pasted, ReadBy, Typed, Typing};

// A chord's action comes first, whatever has the keys: only a key
// that is no chord's is typing.
pub(super) fn key(state: &mut State, key: &KeyInput, handed: Handed<'_>) -> bool {
    let shows_again = key.press == Press::Pressed && blink::key(state, handed.now);
    key_does(state, key, handed) || shows_again
}

fn key_does(state: &mut State, key: &KeyInput, handed: Handed<'_>) -> bool {
    let key_is = match state.keymap.key_is(key, state.modifiers) {
        KeyIs::Action(action) if editing::declines(state, action) => KeyIs::Typing,
        other => other,
    };
    match key_is {
        KeyIs::Action(action) => {
            state.menu_bar.key_may_run(action, handed.now) && {
                actions::run(state, action, handed);
                true
            }
        }
        // A chord held down runs once: typed, what the system sends
        // again for it would reach a shell.
        KeyIs::RestOfChord => false,
        // With the moment, as a key there may run an action.
        KeyIs::Typing if state.over.is_open() => over::key(state, key, handed),
        KeyIs::Typing => {
            let typist = typist(state);
            let typed = Typing::Key {
                key,
                held: state.modifiers,
                keyboard: state.keyboard,
                history: state.history.known(),
                date: handed.date,
                by: ReadBy {
                    home: state.home.as_deref(),
                    rules: state.contents.rules(),
                },
            };
            let places = Places {
                sidebar: &mut state.sidebar,
                tabs: &mut state.mux,
                contents: &mut state.contents,
            };
            hand(typist, places, typed).new
        }
    }
}

// What an input method sends is typing, and goes where a key that
// types does: it is never a chord, so the keymap is not asked.
pub(super) fn composing(state: &mut State, composing: &Composing) -> bool {
    typing(state, Typing::Composing(composing)).new
}

pub(super) fn composed(state: &mut State, composed: &Composed) -> bool {
    typing(state, Typing::Composed(composed)).new
}

// What is pasted is typing too, and goes where a key that types
// does, as it was copied: who takes it says what it is typed as.
// What came of it is handed back whole, for whoever pasted to say
// on screen, where a key's is the log's alone.
pub(super) fn paste(state: &mut State, pasted: Pasted<'_>) -> Typed<bool> {
    typing(state, Typing::Paste(pasted))
}

// The menu's side of one press: the system may send a chord that is
// also a menu line's key here, to `key`, or to both.
pub(super) fn pick(state: &mut State, action: Action, handed: Handed<'_>) -> bool {
    state.menu_bar.menu_may_run(action, handed.now) && {
        actions::run(state, action, handed);
        true
    }
}

// It is worked out each time and never kept, so it cannot say a pane
// that has closed or a sidebar that has let the keys go.
#[derive(Clone, Copy)]
pub(super) enum Typist {
    // The palette, or the sheet of keys, over all the rest.
    Over,
    Sidebar,
    Pane(PaneId),
    // The settings page, in a pane's place.
    Page(PaneId),
}

// The pane in focus has the keys whenever the sidebar has not. Whether
// they are its box's or its program's is the pane's to say, as that turns
// on its shell (`pane_box.rs`). Nobody has them once the last tab has
// closed and Flux is on its way out.
pub(super) fn typist(state: &State) -> Option<Typist> {
    if state.over.is_open() {
        return Some(Typist::Over);
    }
    if state.sidebar.has_keys() {
        return Some(Typist::Sidebar);
    }
    page_in_front(state)
        .map(Typist::Page)
        .or_else(|| state.mux.current_tab().map(|tab| Typist::Pane(tab.focus())))
}

// The pane of the tab in front, where it holds the settings page.
pub(super) fn page_in_front(state: &State) -> Option<PaneId> {
    let pane = state.mux.current_tab()?.focus();
    pages::holds(&state.contents, pane).then_some(pane)
}

// The pane whose menu the keys would go to, were one open: over its box, or
// on the settings page it holds.
pub(super) fn has_the_menu(state: &State) -> Option<PaneId> {
    has_keyboard(state).or_else(|| page_with_the_keys(state))
}

pub(super) fn page_with_the_keys(state: &State) -> Option<PaneId> {
    match typist(state)? {
        Typist::Page(pane) => Some(pane),
        Typist::Over | Typist::Sidebar | Typist::Pane(_) => None,
    }
}

// None where the sidebar has them, or the settings page: a page's pane has
// no shell. Whether the window has the keyboard is no matter: a line of the
// menu bar acts here too.
pub(super) fn pane_with_the_keys(state: &State) -> Option<PaneId> {
    match typist(state)? {
        Typist::Over | Typist::Sidebar | Typist::Page(_) => None,
        Typist::Pane(pane) => Some(pane),
    }
}

// The pane that has the keyboard: the one a key typed now would go
// to, where that is a pane, and only while the window has the
// keyboard. It is said here and nowhere else. The views draw a
// pane's cursor by it, solid in this pane and a border in every
// other, and what fills the panes tells a program by it that it
// gained the keyboard or lost it: so a program is told it has the
// keyboard just when its cursor says so, not while the sidebar's
// search field has the keys and not in a pane beside the one in
// focus.
pub(super) fn has_keyboard(state: &State) -> Option<PaneId> {
    match typist(state)? {
        Typist::Over | Typist::Sidebar | Typist::Page(_) => None,
        Typist::Pane(pane) => state.window_has_keyboard.then_some(pane),
    }
}

// Who has the keys is chosen first and what is typed handed to that
// one alone, never tried at each place in turn: what a place gives
// back is whether what is shown changed, not whether it took the
// key. What becomes of it in a pane is not said here: what fills the
// pane knows.
fn typing(state: &mut State, typed: Typing<'_>) -> Typed<bool> {
    if state.over.is_open() {
        return in_the_over(state, typed);
    }
    let typist = typist(state);
    let places = Places {
        sidebar: &mut state.sidebar,
        tabs: &mut state.mux,
        contents: &mut state.contents,
    };
    hand(typist, places, typed)
}

// The places a key may go, apart, as a key is lent a part of the state
// beside them: the sidebar with the tabs its rows are of, and what fills
// the panes.
struct Places<'a> {
    sidebar: &'a mut Sidebar,
    tabs: &'a mut Mux,
    contents: &'a mut Contents,
}

fn hand(typist: Option<Typist>, places: Places<'_>, typed: Typing<'_>) -> Typed<bool> {
    let Places {
        sidebar,
        tabs,
        contents,
    } = places;
    match typist {
        Some(Typist::Sidebar) => in_the_sidebar(sidebar, tabs, contents, typed),
        // What fills the panes asks its pages first.
        Some(Typist::Pane(pane) | Typist::Page(pane)) => contents.type_in(pane, typed),
        // What lies over the window is handed its own (`in_the_over`).
        Some(Typist::Over) | None => Typed::nothing(),
    }
}

// Its field takes what an input method made and what is pasted as text. A key
// is handed there with the moment (`key_does`), and what is being composed is
// not shown there.
fn in_the_over(state: &mut State, typed: Typing<'_>) -> Typed<bool> {
    let new = match typed {
        Typing::Key { .. } | Typing::Composing(_) => false,
        Typing::Composed(composed) => over::typed(state, &composed.text),
        Typing::Paste(Pasted::Text(text)) => over::typed(state, text),
        Typing::Paste(Pasted::Files(_)) => {
            return Typed {
                new: false,
                outcome: Outcome::FilesNotTaken,
            };
        }
    };
    Typed {
        new,
        outcome: Outcome::Taken,
    }
}

// The sidebar is the views' and cannot name the engine's message, so
// each kind is handed to the method it has for it.
fn in_the_sidebar(
    sidebar: &mut Sidebar,
    tabs: &mut Mux,
    contents: &Contents,
    typed: Typing<'_>,
) -> Typed<bool> {
    let new = match typed {
        // A field of Flux's own reads no key as a program would. Whether a
        // key picks a tab its search found is the sidebar's to say.
        Typing::Key { key, held, by, .. } => sidebar
            .picks(key, tabs, contents, by.home)
            .unwrap_or_else(|| sidebar.key(key, held)),
        Typing::Composing(composing) => sidebar.compose(composing),
        Typing::Composed(composed) => sidebar.composed(&composed.text),
        Typing::Paste(Pasted::Text(text)) => sidebar.paste(text),
        // Its one field holds what tabs are searched by, and no
        // file's path is that.
        Typing::Paste(Pasted::Files(_)) => {
            return Typed {
                new: false,
                outcome: Outcome::FilesNotTaken,
            };
        }
    };
    // A field of Flux's own has no program to refuse it.
    Typed {
        new,
        outcome: Outcome::Taken,
    }
}
