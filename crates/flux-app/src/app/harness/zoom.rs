//! Zoom: one pane shown alone, and all the ways zoom ends.

use crate::keys::Action;

use super::shared::split_app;
use super::test_app::{PROMPT, RUNNING, TestApp};

#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn zoom_shows_the_focused_pane_alone_and_restores_it() {
    let Some(mut t) = split_app() else { return };
    let half = t.focus_width();
    let split_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    let hidden_resizes = t.resize_count(0);

    t.act(Action::ZoomPane);
    assert!(t.zoomed());
    assert_eq!((t.shown(), t.panes()), (1, 2), "hidden, not closed");
    assert!(t.focus_width() > half * 1.9, "the pane takes the whole tab");
    let zoomed_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    assert!(
        zoomed_size.0 > split_size.0,
        "its shell is told the new width"
    );
    assert!(t.notice(), "a notice says panes are hidden");

    t.act(Action::ZoomPane);
    assert!(!t.zoomed());
    assert_eq!(t.shown(), 2);
    assert_eq!(t.focus_width(), half);
    assert_eq!(
        *t.shell(1).resizes.lock().unwrap().last().unwrap(),
        split_size
    );
    assert!(!t.notice());
    assert_eq!(
        t.resize_count(0),
        hidden_resizes,
        "the hidden pane's shell was never resized"
    );
}

#[test]
fn zoom_does_nothing_in_a_tab_with_one_pane() {
    let Some(mut t) = TestApp::new() else { return };
    let resizes = t.resize_count(0);
    t.act(Action::ZoomPane);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.resize_count(0), resizes);
}

#[test]
fn a_hidden_pane_keeps_running_and_cannot_be_clicked() {
    let Some(mut t) = split_app() else { return };
    let right = t.app.term.mux.focused_pane().unwrap().id;
    let (x, y) = t.in_pane();
    let left_x = x - f64::from(t.focus_width());
    t.act(Action::ZoomPane);

    // Where the left pane used to be now belongs to the zoomed one.
    t.click(left_x, y);
    assert_eq!(t.app.term.mux.focused_pane().unwrap().id, right);
    assert!(t.zoomed());

    // Its shell still prints, and the text is there on return.
    t.feed(0, b"still here\r\n");
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneLeft);
    let left = t.app.term.mux.focused_pane_mut().unwrap();
    let grid = left.terminal.grid_snapshot();
    let text: String = grid.cells.iter().map(|c| c.character).collect();
    assert!(text.contains("still here"), "hidden pane's output was kept");
}

#[test]
fn moving_focus_leaves_zoom_and_moves() {
    let Some(mut t) = split_app() else { return };
    let right = t.app.term.mux.focused_pane().unwrap().id;
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneLeft);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.shown(), 2);
    assert_ne!(
        t.app.term.mux.focused_pane().unwrap().id,
        right,
        "focus moved"
    );
}

#[test]
fn splitting_leaves_zoom_so_the_new_pane_is_seen() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.act(Action::SplitDown);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (3, 3));
}

#[test]
fn closing_the_zoomed_pane_brings_the_others_back() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    t.act(Action::ClosePane);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (2, 2));
}

#[test]
fn zoom_ends_when_the_zoomed_shell_exits_or_the_last_hidden_one_does() {
    // The zoomed pane's own shell exits.
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.exit(1);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 1));

    // The only hidden pane's shell exits: nothing is hidden any more.
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.exit(0);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 1));

    // One of two hidden panes exits: still zoomed over the other.
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    t.exit(0);
    assert!(t.zoomed() && t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 2));
}

#[test]
fn zoom_belongs_to_its_tab() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.act(Action::NewTab);
    assert!(!t.zoomed() && !t.notice(), "the new tab is not zoomed");
    t.act(Action::Group1);
    assert!(t.zoomed() && t.notice(), "the first tab still is");
    assert_eq!(t.shown(), 1);
}

#[test]
fn a_close_confirmation_gives_way_to_the_zoom_notice_again() {
    let Some(mut t) = split_app() else { return };
    t.stop_clock();
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
    // First press arms the confirmation; the pane is still there.
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 2);
    assert!(t.zoomed());
    assert!(t.notice_text().contains("again to close"));
    // Not followed through: once the window lapses the tab's own
    // notice is the one that belongs on screen.
    t.app
        .notices
        .age_question(std::time::Duration::from_secs(10));
    t.app
        .handle_resize(t.app.view.screen.width, t.app.view.screen.height);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
    // Armed again and followed through: the pane closes, zoom ends.
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1);
    assert!(!t.zoomed() && !t.notice());
}

/// Regression (review): an arrow toward the tab's edge ended zoom in
/// the model but drew nothing, leaving the notice up and the pane's
/// full-width grid painted over its neighbor.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn an_arrow_toward_the_edge_leaves_zoom_and_redraws() {
    let Some(mut t) = split_app() else { return };
    let half = t.focus_width();
    let split_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    let right = t.app.term.mux.focused_pane().unwrap().id;
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneRight);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.app.term.mux.focused_pane().unwrap().id, right);
    assert_eq!(t.focus_width(), half);
    assert_eq!(
        *t.shell(1).resizes.lock().unwrap().last().unwrap(),
        split_size
    );
}

/// The hidden pane is resized once, on return, to whatever the window
/// has become — not on every change made while it was hidden.
#[test]
fn a_hidden_pane_catches_up_with_the_window_once_on_return() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    let hidden_before = t.resize_count(0);
    let (w, h) = (t.app.view.screen.width, t.app.view.screen.height);
    t.app.handle_resize(w - 200, h - 100);
    t.act(Action::FontBigger);
    t.act(Action::ToggleSidebar);
    assert_eq!(t.resize_count(0), hidden_before, "left alone while hidden");
    assert!(t.zoomed() && t.notice());

    t.act(Action::ZoomPane);
    assert_eq!(
        t.resize_count(0),
        hidden_before + 1,
        "resized once on return"
    );
    let left = t.shell(0).resizes.lock().unwrap().last().copied().unwrap();
    let right = t.shell(1).resizes.lock().unwrap().last().copied().unwrap();
    assert_eq!(left.1, right.1, "both panes share the new height");
}

#[test]
fn the_zoom_notice_counts_what_is_still_hidden() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 2 panes hidden");
    t.exit(0);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
}
