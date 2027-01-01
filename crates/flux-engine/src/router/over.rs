use flux_input::{KeyInput, Wheel};
use flux_keys::Action;
use flux_math::{Rect, Size};
use flux_settings::Change;
use flux_theme::{DEFAULT_THEME, Theme};
use flux_views::{Hit, MenuHit};

use super::{State, actions, deeds, live, scene};
use crate::handed::Handed;
use crate::over::{Did, Thing};

pub(super) fn toggle_palette(state: &mut State) {
    state.over.toggle_palette(&state.keymap);
    let _left = state.sidebar.leave_search();
}

// The old Flux's: each theme is seen in the window as its row is chosen, and
// only a pick changes the settings file.
pub(super) fn toggle_themes(state: &mut State) {
    let in_use = state.theme_named.as_deref().unwrap_or(DEFAULT_THEME);
    state.over.toggle_themes(&state.themes, in_use);
    let _left = state.sidebar.leave_search();
}

// The colors the window is shown in: its own, but while the list of themes
// is open on another.
pub(super) fn theme(state: &State) -> &Theme {
    state.over.previewed().unwrap_or(&state.theme)
}

// The themes there are changed: a list of them that is open has the new
// ones. True where one is.
pub(super) fn themes_listed(state: &mut State) -> bool {
    state.over.themes_listed(&state.themes)
}

pub(super) fn toggle_sheet(state: &mut State) {
    state.over.toggle_sheet();
    let _left = state.sidebar.leave_search();
}

// Before an action runs: what lies over the window is gone, so the action is
// done where it can be seen. But for what opens or closes it, which says so
// itself, and for what edits a line, which is the field's there.
pub(super) fn gives_way_to(state: &mut State, action: Action) {
    match action {
        Action::CommandPalette
        | Action::ShowShortcuts
        | Action::PickTheme
        | Action::Undo
        | Action::Redo
        | Action::Cut
        | Action::Copy
        | Action::Paste => {}
        Action::NewTab
        | Action::CloseTab
        | Action::NextTab
        | Action::PrevTab
        | Action::Tab1
        | Action::Tab2
        | Action::Tab3
        | Action::Tab4
        | Action::Tab5
        | Action::Tab6
        | Action::Tab7
        | Action::Tab8
        | Action::LastTab
        | Action::SplitRight
        | Action::SplitDown
        | Action::ClosePane
        | Action::FocusPaneLeft
        | Action::FocusPaneRight
        | Action::FocusPaneUp
        | Action::FocusPaneDown
        | Action::ToggleSidebar
        | Action::SidebarRail
        | Action::ToggleFooter
        | Action::OpenSettings
        | Action::ScrollLineUp
        | Action::ScrollLineDown
        | Action::ScrollPageUp
        | Action::ScrollPageDown
        | Action::PrevBlock
        | Action::NextBlock
        | Action::CopyBlockOutput
        | Action::RerunBlock
        | Action::ClearPane
        | Action::FontBigger
        | Action::FontSmaller
        | Action::FontReset
        | Action::ZoomPane
        | Action::Quit => {
            let _was_open = state.over.close();
        }
    }
}

pub(super) fn key(state: &mut State, key: &KeyInput, handed: Handed<'_>) -> bool {
    let did = state.over.key(key, state.modifiers, &state.keymap);
    done(state, did, handed)
}

pub(super) fn typed(state: &mut State, text: &str) -> bool {
    state.over.typed(text, &state.keymap)
}

// A press on a row picks it, one on the rest of it does nothing, and one off
// it closes it and is no press on what is there.
pub(super) fn press(state: &mut State, hit: Option<Hit>, handed: Handed<'_>) -> bool {
    let did = match hit {
        Some(Hit::Menu(MenuHit::Row(row))) => state.over.pick(row),
        Some(Hit::Menu(MenuHit::Ground)) => Did::Nothing,
        Some(
            Hit::Button(_)
            | Hit::Sidebar(_)
            | Hit::Pane(_)
            | Hit::Gap(_)
            | Hit::Foot(_)
            | Hit::Page(_),
        )
        | None => {
            let _was_open = state.over.close();
            Did::Closed
        }
    };
    done(state, did, handed)
}

// A right press picks nothing: off it, it closes as at a left press, and
// on it nothing is done.
pub(super) fn right_press(state: &mut State, hit: Option<Hit>) -> bool {
    !matches!(hit, Some(Hit::Menu(_))) && state.over.close()
}

pub(super) fn turned(state: &mut State, wheel: Wheel) -> bool {
    state.over.scroll(wheel)
}

// At each keep: its list has as many rows in view as there is room for, and
// closes where there is room for none, as it would take the keys unseen. True
// where it closed.
pub(super) fn fit(state: &mut State, handed: Handed<'_>) -> bool {
    if thing_is_gone(state) {
        return state.over.close();
    }
    if !state.over.has_a_list() {
        return false;
    }
    match scene::over_rows_in_view(state, handed) {
        Some(in_view) => {
            state.over.fit(in_view);
            false
        }
        None => state.over.close(),
    }
}

// Whether the menu that is open is of a tab that has closed since: its
// shell ended, or its last pane went. Then it has nothing to do. So with a
// block whose pane is no longer in the tab in front. A block that left its
// pane is not asked about at each keep: a pick of its row says it is gone.
fn thing_is_gone(state: &State) -> bool {
    match state.over.hung_of() {
        Some(Thing::Tab(tab)) => state.mux.tabs().iter().all(|open| open.id() != tab),
        Some(Thing::Block(pane, _)) => {
            let in_front = state.mux.current_tab();
            in_front.is_none_or(|tab| tab.pane(pane).is_none())
        }
        None => false,
    }
}

// What a menu asked for by a right press hangs from: where the pointer is.
pub(super) fn at_the_pointer(state: &State) -> Option<Rect> {
    let at = state.pointer?;
    Some(Rect {
        origin: at,
        size: Size::new(0.0, 0.0),
    })
}

fn done(state: &mut State, did: Did, handed: Handed<'_>) -> bool {
    match did {
        Did::Nothing => false,
        Did::Changed | Did::Closed => true,
        Did::Picked(action) => {
            actions::run(state, action, handed);
            true
        }
        Did::Kept(name) => {
            live::set(state, &Change::Theme(name));
            true
        }
        Did::Deed(deed) => {
            deeds::run(state, deed, handed.now);
            true
        }
    }
}
