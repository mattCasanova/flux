use std::mem;
use std::time::Instant;

use flux_mux::PaneId;

use super::{State, keys, noticed, over, page, refusal, scene, way_out};
use crate::changes::ChangesAsked;
use crate::contents::{beside, completions, menus};
use crate::handed::Handed;
use crate::keep_with::KeepWith;
use crate::kept::{Kept, Round, Unfilled};
use crate::program_copies;
use crate::typing::ReadBy;

// What fills the panes is brought back in step with the mux and the
// layout, and where a pane's shell has ended, or could not be
// started, the mux is brought back in step with that. Before it, what the
// settings page asked for is done, and after it the page is told what the
// window then has (`page.rs`). Then each pane is
// put in the folder its shell says it is in. True when what is drawn
// changed, a tab's row among it.
//
// The panes are kept, and most often that is all. Where the keep
// hands panes back, each is acted on and the panes are kept again,
// as a closed pane changes the room of the rest: a round. A pane
// with no shell is acted on in the first round and in no other, as
// each keep starts a process for it, on the thread that draws. A
// round may be followed by another: a pane told its new size, or
// shown again as its tab comes in front, is asked what it has, and
// may say then that its shell has ended too. `Round::More` is given
// only where every pane closed is gone, and no keep opens a pane,
// so there are never more rounds than there were panes.
//
// This file is no switch: it holds a rule, the one rule kept beside
// the router. The rule is the state's and no part's: it joins
// the mux, what fills the panes, the notices and the way out, and
// no one of them knows the others.
pub(super) fn keep(state: &mut State, handed: Handed<'_>) -> bool {
    let page_asked = page::answer(state, handed.now);
    let shows_another = in_rounds(state, handed);
    let moved = folders_follow(state);
    ask_for_branches(state);
    let tabbed = ask_for_completions(state, handed);
    let noticed = noticed::say(state, handed.now);
    let rows_changed = state.contents.rows_changed() || noticed;
    let menu_changed = fit_the_menu(state, handed);
    let over_closed = over::fit(state, handed);
    ask_of_the_row_chosen(state, handed.now);
    let beside_changed = look_beside(state, handed.now);
    let page_changed = page::show(state, handed) || page_asked;
    let over_all = menu_changed || over_closed;
    moved || rows_changed || shows_another || over_all || beside_changed || page_changed || tabbed
}

// Last, as any change may have opened the menu, closed it, given it other rows
// or left it other room. True when it opened or closed: a take may have closed
// it, which changes no frame.
fn fit_the_menu(state: &mut State, handed: Handed<'_>) -> bool {
    let has_keys = keys::has_keyboard(state);
    // A list hidden for want of room is asked for again: there may be room now.
    if let Some(pane) = has_keys {
        menus::show_what_is_hidden(&mut state.contents, pane);
    }
    let has_the_menu = keys::has_the_menu(state);
    let open = has_the_menu.filter(|pane| menus::is_open(&state.contents, *pane));
    if let Some(pane) = open {
        let in_view = scene::menu_rows_in_view(state, handed);
        menus::fit(&mut state.contents, pane, in_view);
    }
    let is_open = open.is_some_and(|its| menus::is_open(&state.contents, its));
    mem::replace(&mut state.menu_is_open, is_open) != is_open
}

// After the menu is fitted, as that may move it to another row: what the row
// it stands on is, for the card beside it.
fn ask_of_the_row_chosen(state: &mut State, now: Instant) {
    let asked =
        keys::has_keyboard(state).and_then(|pane| menus::detail_to_ask(&mut state.contents, pane));
    if let Some(asked) = asked {
        state.paths.look_closely(asked, now);
    }
}

// And after that, as what is offered is not while a menu is open: the colors of
// the line being typed, and what may follow it.
fn look_beside(state: &mut State, now: Instant) -> bool {
    let Some(pane) = keys::has_keyboard(state) else {
        return false;
    };
    let history = state.history.known();
    let by = ReadBy {
        home: state.home.as_deref(),
        rules: state.contents.rules(),
    };
    let changed = beside::look(&mut state.contents, pane, history, by);
    if let Some(asked) = beside::to_ask(&mut state.contents, pane) {
        state.paths.look_at(asked, now);
    }
    changed
}

fn in_rounds(state: &mut State, handed: Handed<'_>) -> bool {
    let first = keep_once(state, handed);
    if first.unfilled.is_empty() && first.ended.is_empty() {
        return first.changed;
    }
    let mut round = first_round(state, handed, &first);
    while let Round::More(ended) = round {
        round = closed_and_kept(state, handed, &ended);
    }
    true
}

// Last, as any take before may have learned of another folder, in the
// change or in the keep. It moves no pane and tells no shell, so no keep
// follows it. True when a pane is in another, which its tab's row may
// say.
fn folders_follow(state: &mut State) -> bool {
    let mut moved = false;
    for (pane, folder) in state.contents.folders() {
        moved |= state.mux.pane_is_in(pane, folder);
    }
    moved
}

// Of each prompt a take has shown for the first time, in the change or in
// the keep. What is read comes back as news.
fn ask_for_branches(state: &mut State) {
    for asked in state.contents.branches_to_ask() {
        state.changes.ask(ChangesAsked::from(&asked));
        state.branches.ask(asked);
    }
}

// Of each Tab pressed in a box, once. The same. A Tab that waited for the
// folder is done first, so this keep asks for it.
fn ask_for_completions(state: &mut State, handed: Handed<'_>) -> bool {
    let by = ReadBy {
        home: state.home.as_deref(),
        rules: state.contents.rules(),
    };
    let tabbed = completions::tabs_that_waited(&mut state.contents, by);
    for asked in completions::to_ask(&mut state.contents) {
        state.completions.look_up(asked, handed.now);
    }
    tabbed
}

// The panes whose shells ended go first. A pane with no shell stays
// to say why only if it is the only pane there is, and it is to be
// asked that once the others are gone: closed while a pane beside
// it was about to go, it would leave Flux to close with that one,
// unsaid. (No action opens two panes at once today; a saved layout
// will.)
fn first_round(state: &mut State, handed: Handed<'_>, first: &Kept) -> Round {
    close(state, &first.ended);
    for pane in &first.unfilled {
        without_a_shell(state, pane, handed.now);
    }
    keep_once(state, handed).after_closing(&first.ended)
}

fn closed_and_kept(state: &mut State, handed: Handed<'_>, ended: &[PaneId]) -> Round {
    close(state, ended);
    keep_once(state, handed).after_closing(ended)
}

fn close(state: &mut State, ended: &[PaneId]) {
    for pane in ended {
        with_its_shell_ended(state, *pane);
    }
}

fn keep_once(state: &mut State, handed: Handed<'_>) -> Kept {
    let room = scene::panes_room(state, handed);
    let with = KeepWith {
        text: handed.text,
        pixels: handed.pixels,
        // As `over::theme` has it, of the fields alone: the contents are
        // changed in the same breath.
        theme: state.over.previewed().unwrap_or(&state.theme),
        has_keyboard: keys::has_keyboard(state),
        now: handed.now,
    };
    let kept = state.contents.keep(&state.mux, room, with);
    tell_the_history(state, handed);
    write_what_programs_copied(state, handed.now);
    kept
}

// After each keep too, and at each tick: a write that waited is carried
// out when its time comes, with no input.
pub(super) fn write_what_programs_copied(state: &mut State, now: Instant) {
    for copy in state.contents.copies_due(&state.mux, now) {
        program_copies::carry_out(copy, &mut *state.clipboard);
    }
}

// After each keep, as the next drops a pane whose shell has ended, with the
// `exit` or the `exec` it said last.
fn tell_the_history(state: &mut State, handed: Handed<'_>) {
    let asked = state.contents.for_history(&state.mux);
    state.history.take_in(&asked, handed.date);
}

// A pane no shell could be started for is not kept: it is closed, a
// notice says why, and the person is where they were before whatever
// opened it, as when a split or a tab is refused. Closed the mux's
// way alone, a split's pane would hand the focus to the pane after
// it and a new tab's would leave the last tab in front. The only
// pane there is stays, with the reason in it where its shell would
// be: closed, it would take Flux with it, and Flux never closes
// without saying why.
fn without_a_shell(state: &mut State, unfilled: &Unfilled, now: Instant) {
    let pane = unfilled.pane;
    let why = flux_log::chain(&unfilled.why);
    if state.mux.holds_one_pane() {
        log::warn!("{pane:?} stays open to say why it has no shell: {why}");
        state.contents.say_in(unfilled);
        return;
    }
    // It is not the only pane, so a tab is left.
    let _none_left = state.mux.close_pane_by_id(pane);
    if let Some((tab, focus)) = state.contents.was() {
        state.mux.put_back(tab, focus);
    }
    refusal::refuse(state, &format!("{pane:?} is closed"), &why, now);
}

// A pane whose shell has ended is closed as the old Flux closed it,
// by the mux's own rule: its room goes to the other side of its
// split, the focus moves only if it was that pane's, and a tab's
// only pane takes its tab with it, a tab behind as one in front.
// Nothing is said on screen: whoever typed `exit` needs no telling,
// and the log has the end, by the pane's id. The last pane of the
// last tab takes Flux with it, by the way out that closing it by
// hand takes.
//
// A new pane whose shell had ended by its first take is closed the
// same way, and the person is not put back where they were, as
// they are for a pane with no shell. A shell that ends before its
// first take and one that ends a moment after it are one race, and
// what becomes of the focus must not turn on who won it.
fn with_its_shell_ended(state: &mut State, pane: PaneId) {
    if state.mux.close_pane_by_id(pane) {
        way_out::quit(state);
    }
}
