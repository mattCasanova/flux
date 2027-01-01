use flux_input::PointerShape;
use flux_keys::Action;
use flux_math::Point;
use flux_mux::{Axis, Divider};
use flux_views::{Hit, MenuHit, SidebarHit};

use super::{
    State, actions, block_menu, foot, keys, mouse, over, page, scene, selecting, tab_buttons,
    tab_menu,
};
use crate::contents::menus;
use crate::handed::Handed;

// What is under the pointer is what the views mark there, so the
// pointer coming onto a thing that shows it, or off one, is all
// that redraws.
// While a part holds the pointer, a move is that part's and
// nothing is asked what is under it.
pub(super) fn moved(state: &mut State, pointer: Option<Point>, handed: Handed<'_>) -> bool {
    tab_buttons::moved(state, pointer);
    let Some(held) = held(state) else {
        let before = shown_under_the_pointer(state, handed);
        // A block's header shows its button while the pointer is over any
        // of the block.
        let block_before = block_menu::under_the_pointer(state, handed);
        let is_elsewhere = pointer != state.pointer;
        state.pointer = pointer;
        let told = mouse::moved(state, handed);
        let chose = is_elsewhere && choose_the_row_under_it(state, handed);
        let is_on_another = shown_under_the_pointer(state, handed) != before
            || block_menu::under_the_pointer(state, handed) != block_before;
        return is_on_another || told || chose;
    };
    state.pointer = pointer;
    let Some(at) = pointer else {
        return false;
    };
    match held {
        // The sidebar's left is the window's.
        Held::SidebarEdge => state.sidebar.drag(at.x),
        Held::Gap(_) => drag_gap(state, at, handed),
        Held::Selection => selecting::drag(state, at, handed),
        Held::Program => mouse::drag(state, handed),
    }
}

// A menu has one row marked, the last moved to by the pointer or by a key
// (Matt, 2026-12-28): so the pointer coming onto a row chooses it, in
// whichever menu is open. Only as it moves, or as the wheel moves the rows
// under it: a menu that opens under a pointer at rest has the row its keys
// chose.
pub(super) fn choose_the_row_under_it(state: &mut State, handed: Handed<'_>) -> bool {
    let Some(Hit::Menu(MenuHit::Row(row))) = under_the_pointer(state, handed) else {
        return false;
    };
    if state.over.is_open() {
        return state.over.point_at(row);
    }
    keys::has_the_menu(state).is_some_and(|pane| menus::point_at(&mut state.contents, pane, row))
}

// A gap whose pane closed is let go by this move, which may bring
// the pointer, free again, onto a thing that shows it. While the gap
// is held nothing is under it.
fn drag_gap(state: &mut State, to: Point, handed: Handed<'_>) -> bool {
    let room = scene::panes_room(state, handed);
    let cell = state.contents.cell(handed.text);
    let moved = state.main_area.drag(to, room, cell, &mut state.mux);
    moved || shown_under_the_pointer(state, handed).is_some()
}

// A left press: the views say what is under the pointer, and the
// part it belongs to says what a press there does. A press off
// the sidebar takes the keys from its search field: said once, so a
// new thing to press cannot leave them there.
pub(super) fn press(state: &mut State, handed: Handed<'_>) -> bool {
    // The release of the last may never have come.
    state.selects.let_go();
    let _owed = mouse::let_go(state, handed);
    let hit = under_the_pointer(state, handed);
    if state.over.is_open() {
        return over::press(state, hit, handed);
    }
    // The menu that is open closes at a press on anything else. A press on
    // the settings page is the page's to close its list at: one on the
    // list's own control does no more.
    let closed_a_menu = !matches!(hit, Some(Hit::Menu(_) | Hit::Page(_)))
        && keys::has_the_menu(state).is_some_and(|pane| menus::close(&mut state.contents, pane));
    let left_search = !matches!(hit, Some(Hit::Sidebar(_))) && state.sidebar.leave_search();
    let changed = match hit {
        Some(Hit::Button(action)) => press_button(state, action, handed),
        Some(Hit::Sidebar(hit)) => tab_buttons::press(state, hit, handed),
        Some(Hit::Pane(pane)) => {
            let focused = state.mux.focus_pane(pane);
            // In the old Flux's order: the pane has the keys first, then a
            // program that asked for the mouse has the press, then a
            // header's button, and what is left selects.
            let (is_the_programs, told) = mouse::press(state, pane, handed);
            let on_a_button = !is_the_programs && block_menu::press(state, pane, handed);
            let is_free = !is_the_programs && !on_a_button;
            let selected = is_free && selecting::press(state, pane, handed);
            told || on_a_button || selected || focused
        }
        Some(Hit::Gap(gap)) => press_gap(state, gap),
        Some(Hit::Menu(MenuHit::Row(index))) => keys::has_the_menu(state)
            .is_some_and(|pane| menus::pick(&mut state.contents, pane, index)),
        Some(Hit::Page(hit)) => page::press(state, hit),
        Some(Hit::Foot(hit)) => foot::press(state, hit, handed.now),
        Some(Hit::Menu(MenuHit::Ground)) | None => false,
    };
    changed || left_search || closed_a_menu
}

// A file let go over a pane: the pane has the keys as for a press on it,
// and no more of a press is done, for nothing was pressed. What lies over
// the window keeps the keys it has.
pub(super) fn let_go_of_a_file(state: &mut State, at: Point, handed: Handed<'_>) {
    if state.over.is_open() {
        return;
    }
    if let Some(Hit::Pane(pane)) = scene::hit(state, handed, at) {
        let _left = state.sidebar.leave_search();
        let _focused = state.mux.focus_pane(pane);
    }
}

// A right press: on a tab's row it opens the tab's menu where the pointer
// is, on a block its pane has the keys and the block's menu opens there,
// and elsewhere it does nothing at all. What lies over the window
// closes at one off it, as at a left press, and it goes no further. A menu
// open over a pane closes as this one opens: there is never more than one.
pub(super) fn right_press(state: &mut State, handed: Handed<'_>) -> bool {
    let hit = under_the_pointer(state, handed);
    if state.over.is_open() {
        return over::right_press(state, hit);
    }
    let mut focused = false;
    let opened = match hit {
        Some(Hit::Sidebar(
            SidebarHit::Row(row) | SidebarHit::Close(row) | SidebarHit::More(row),
        )) => tab_menu::open_at_the_pointer(state, row),
        Some(Hit::Pane(pane)) => {
            focused = state.mux.focus_pane(pane);
            block_menu::open_at_the_pointer(state, pane, handed)
        }
        Some(
            Hit::Sidebar(SidebarHit::Search | SidebarHit::Edge | SidebarHit::Ground)
            | Hit::Button(_)
            | Hit::Gap(_)
            | Hit::Menu(_)
            | Hit::Foot(_)
            | Hit::Page(_),
        )
        | None => false,
    };
    if opened {
        let _closed =
            keys::has_the_menu(state).is_some_and(|pane| menus::close(&mut state.contents, pane));
    }
    opened || focused
}

fn press_button(state: &mut State, action: Action, handed: Handed<'_>) -> bool {
    actions::run(state, action, handed);
    true
}

// A gap held is drawn as one that is not.
const fn press_gap(state: &mut State, gap: Divider) -> bool {
    state.main_area.take_hold(gap);
    false
}

// By what is held, so a new thing to hold is a new arm here too.
pub(super) fn let_go(state: &mut State, handed: Handed<'_>) -> bool {
    match held(state) {
        Some(Held::Program) => mouse::let_go(state, handed),
        Some(Held::SidebarEdge) => state.sidebar.let_go(),
        Some(Held::Gap(_)) => state.main_area.let_go(),
        Some(Held::Selection) => selecting::let_go(state, handed),
        None => false,
    }
}

// What under the pointer is drawn differently for its being
// there: a move onto, or off, anything else redraws nothing.
fn shown_under_the_pointer(state: &State, handed: Handed<'_>) -> Option<Hit> {
    under_the_pointer(state, handed).filter(|hit| hit.shows_the_pointer())
}

// Nothing, while a part holds the pointer: no row is marked and
// no tooltip shown under a pointer that is dragging.
pub(super) fn under_the_pointer(state: &State, handed: Handed<'_>) -> Option<Hit> {
    let at = free_pointer(state)?;
    scene::hit(state, handed, at)
}

pub(super) const fn free_pointer(state: &State) -> Option<Point> {
    if held(state).is_some() {
        None
    } else {
        state.pointer
    }
}

// Each part keeps its own hold; this is the one place that asks
// them all, so a new thing to hold is a new arm wherever a hold
// matters.
const fn held(state: &State) -> Option<Held> {
    if state.sidebar.holds_pointer() {
        return Some(Held::SidebarEdge);
    }
    if state.selects.drags() {
        return Some(Held::Selection);
    }
    if state.reports.holds() {
        return Some(Held::Program);
    }
    match state.main_area.held_axis() {
        Some(axis) => Some(Held::Gap(axis)),
        None => None,
    }
}

// The old Flux's: the resize arrows over the sidebar's edge or a
// gap between panes, and for as long as one is held, wherever the
// pointer goes.
pub(super) fn shape(state: &State, handed: Handed<'_>) -> PointerShape {
    match held(state) {
        Some(Held::SidebarEdge) => PointerShape::SplitAcross,
        Some(Held::Gap(axis)) => arrows_along(axis),
        Some(Held::Selection | Held::Program) => PointerShape::Arrow,
        None => match under_the_pointer(state, handed) {
            Some(Hit::Sidebar(SidebarHit::Edge)) => PointerShape::SplitAcross,
            Some(Hit::Gap(gap)) => arrows_along(gap.axis()),
            Some(
                Hit::Button(_)
                | Hit::Pane(_)
                | Hit::Menu(_)
                | Hit::Foot(_)
                | Hit::Page(_)
                | Hit::Sidebar(
                    SidebarHit::Row(_)
                    | SidebarHit::Close(_)
                    | SidebarHit::More(_)
                    | SidebarHit::Search
                    | SidebarHit::Ground,
                ),
            )
            | None => PointerShape::Arrow,
        },
    }
}

// What holds the pointer: every move is its own until it lets go.
#[derive(Clone, Copy)]
enum Held {
    SidebarEdge,
    Gap(Axis),
    // In a pane, of its output or of the line in its box.
    Selection,
    // A pane's program was sent the press, and is owed its release.
    Program,
}

// The gap of a split across moves left and right, and of one down, up
// and down.
const fn arrows_along(axis: Axis) -> PointerShape {
    match axis {
        Axis::Across => PointerShape::SplitAcross,
        Axis::Down => PointerShape::SplitDown,
    }
}
