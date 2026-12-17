//! The flag a background tab raises when a command ends or the
//! bell rings there.

use std::time::Instant;

use super::support::{RUN, done, feed, mux_with_tabs};
use crate::{Attention, MuxState};

#[test]
fn a_command_finishing_in_a_background_tab_flags_it() {
    let mut mux = mux_with_tabs(3);
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    assert_eq!(mux.tabs[1].attention, None, "still running: no flag yet");
    feed(&mut mux, 1, &done(0));
    assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));

    feed(&mut mux, 2, RUN);
    feed(&mut mux, 2, &done(2));
    assert_eq!(mux.tabs[2].attention, Some(Attention::Failed));
    assert_eq!(mux.tabs[0].attention, None);
}

#[test]
fn the_tab_on_screen_is_never_flagged() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 0, RUN);
    feed(&mut mux, 0, &done(1));
    mux.note_bell(0);
    assert_eq!(mux.tabs[0].attention, None);
}

#[test]
fn showing_a_tab_clears_its_flag() {
    let mut mux = mux_with_tabs(3);
    mux.select_tab(0);
    for tab in [1, 2] {
        feed(&mut mux, tab, RUN);
        feed(&mut mux, tab, &done(1));
    }
    mux.select_tab(1);
    assert_eq!(mux.tabs[1].attention, None, "select");
    assert_eq!(mux.tabs[2].attention, Some(Attention::Failed), "untouched");
    mux.cycle_tab(1);
    assert_eq!(mux.tabs[2].attention, None, "cycle");

    // Closing the tab on screen shows its neighbour.
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &done(0));
    assert!(mux.tabs[1].attention.is_some());
    mux.close_tab(0);
    assert_eq!(mux.current_tab, 0);
    assert_eq!(mux.tabs[0].attention, None, "close");
}

#[test]
fn the_more_important_flag_wins_whatever_the_order() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &done(3));
    mux.note_bell(1);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &done(0));
    assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));

    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &done(0));
    mux.note_bell(1);
    assert_eq!(mux.tabs[1].attention, Some(Attention::Bell));
    mux.note_bell(7); // no such tab: ignored
}

/// Typed ahead: the first command fails and the shell starts the
/// next at once, all inside one batch of output. The failure must
/// not be lost, and the later success must not paint over it.
#[test]
fn a_failure_followed_at_once_by_the_next_command_is_still_flagged() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 1, RUN);
    let mut batch = done(2);
    batch.extend_from_slice(RUN);
    feed(&mut mux, 1, &batch);
    assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));
    feed(&mut mux, 1, &done(0));
    assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));

    // A whole command inside one batch is seen too.
    let mut whole = RUN.to_vec();
    whole.extend_from_slice(&done(0));
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    feed(&mut mux, 1, &whole);
    assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));
}

/// Commands that finished while a tab was on screen are spent:
/// leaving the tab afterwards must not flag it for them.
#[test]
fn what_finished_on_screen_is_not_reported_after_leaving() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(1);
    feed(&mut mux, 1, RUN);
    feed(&mut mux, 1, &done(1));
    mux.select_tab(0);
    assert_eq!(mux.track_activity(), vec![], "nothing ended since");
    assert_eq!(mux.tabs[1].attention, None);
}

/// A command that was already running when the tab went to the
/// background still flags it when it ends.
#[test]
fn a_command_started_on_screen_and_finished_off_screen_flags_the_tab() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(1);
    feed(&mut mux, 1, RUN);
    mux.select_tab(0);
    feed(&mut mux, 1, &done(0));
    assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));
}

/// Feed `bytes` to the focused pane of tab `tab`, with no look at what
/// ended: a test that feeds several panes looks once, after.
fn feed_only(mux: &mut MuxState, tab: usize, bytes: &[u8]) {
    let pane = mux.tabs[tab].focused_pane_mut().unwrap();
    pane.terminal.process_bytes(bytes, Instant::now());
}

/// The panes whose command ended are named, in the tab on screen as
/// behind it, a failure as a success; one still running is not, and
/// nothing is named twice.
#[test]
fn track_activity_names_the_panes_whose_command_ended() {
    let mut mux = mux_with_tabs(3);
    mux.select_tab(0);
    let ids: Vec<_> = (0..3).map(|tab| mux.tabs[tab].focus).collect();
    assert_eq!(feed(&mut mux, 1, RUN), vec![], "still running");
    assert_eq!(feed(&mut mux, 1, &done(0)), vec![ids[1]]);
    assert_eq!(mux.track_activity(), vec![], "named once");

    for tab in 0..3 {
        feed_only(&mut mux, tab, RUN);
    }
    feed_only(&mut mux, 0, &done(2));
    feed_only(&mut mux, 2, &done(0));
    assert_eq!(
        mux.track_activity(),
        vec![ids[0], ids[2]],
        "one look, two ends"
    );
}

/// The program's report that it is in `state` (OSC 7501).
fn says(state: &str) -> Vec<u8> {
    format!("\x1b]7501;state={state}\x1b\\").into_bytes()
}

/// A program that says it is done, or failed, after working is named
/// as a command that ended is; one that says so with no work before,
/// or says it is working, is not.
#[test]
fn track_activity_names_the_panes_whose_program_said_done() {
    for end in ["done", "error"] {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        let id = mux.tabs[1].focus;
        assert_eq!(feed(&mut mux, 1, RUN), vec![]);
        assert_eq!(
            feed(&mut mux, 1, &says(end)),
            vec![],
            "{end} with no work before"
        );
        assert_eq!(feed(&mut mux, 1, &says("working")), vec![], "working");
        assert_eq!(
            feed(&mut mux, 1, &says(end)),
            vec![id],
            "{end} after working"
        );
    }
}
