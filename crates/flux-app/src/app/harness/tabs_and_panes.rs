//! Tabs and panes: opening, closing, focus, window and text size
//! changes, and where new shells start.

use crate::keys::Action;

use super::shells::Refuse;
use super::test_app::{PROMPT, RUNNING, TestApp};

#[test]
fn tab_and_pane_actions_do_what_they_say() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert_eq!((t.tabs(), t.current_tab()), (2, 1));
    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0);
    t.act(Action::NextTab);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::PrevTab);
    assert_eq!(t.current_tab(), 0);

    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2);
    let right = t.app.term.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    let left = t.app.term.mux.focused_pane().unwrap().id;
    assert_ne!(left, right, "focus moved to the other pane");

    // Each pane has its own input box.
    t.type_text("left");
    t.act(Action::FocusPaneRight);
    assert_eq!(t.input(), "");
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.input(), "left");

    t.act(Action::ClosePane);
    assert_eq!((t.panes(), t.tabs()), (1, 2));
    t.act(Action::CloseTab);
    assert_eq!(t.tabs(), 1);
    assert!(!t.app.quitting);
}

#[test]
fn closing_the_last_tab_ends_the_app() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ClosePane);
    assert!(t.app.quitting, "the lone pane was the lone tab");
}

/// With one pane the leader+arrow chords have nowhere to go, so they
/// fall through and move the cursor; with a split they move focus.
#[test]
fn pane_focus_arrows_move_the_cursor_when_there_is_one_pane() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("abc");
    assert_eq!(t.cursor(), 3);
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.cursor(), 2, "fell through to the input box");

    t.act(Action::SplitRight);
    t.type_text("xy");
    let before = t.app.term.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    assert_ne!(t.app.term.mux.focused_pane().unwrap().id, before);
    t.act(Action::FocusPaneRight);
    assert_eq!(t.cursor(), 2, "the cursor in the split pane did not move");
}

/// A tab's only pane with a command running: the first press warns,
/// the second closes. (Pane and tab confirmations used to cancel each
/// other, so this could never close.)
#[test]
fn a_lone_busy_pane_closes_on_the_second_press() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);

    t.act(Action::ClosePane);
    assert_eq!(t.tabs(), 2, "first press only warns");
    assert!(t.app.notices.asked_about().is_some());
    t.act(Action::ClosePane);
    assert_eq!(t.tabs(), 1, "second press closes");
}

#[test]
fn text_size_keys_refit_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = |t: &TestApp| t.app.term.mux.focused_pane().unwrap().terminal.cols();
    let normal = cols(&t);
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    assert!(cols(&t) < normal, "bigger text, fewer columns");
    t.act(Action::FontReset);
    assert_eq!(cols(&t), normal);
    t.act(Action::FontSmaller);
    assert!(cols(&t) > normal);
}

/// Moving to a display with another scale sends the new scale and
/// then the new size. Each shell must be resized once, to the final
/// grid — not once against the old size and again against the new.
#[test]
fn a_scale_change_resizes_each_shell_once() {
    let Some(mut t) = TestApp::new() else { return };
    let before = t.shell(0).resizes.lock().unwrap().len();
    let grid = |t: &TestApp| {
        let terminal = &t.app.term.mux.focused_pane().unwrap().terminal;
        (terminal.cols(), terminal.rows())
    };
    let at_2x = grid(&t);

    // 1600x1000 @2x → the same window on a 1x display: 800x500.
    t.app.on_scale_changed(1.0, (800, 500));
    t.app.handle_resize(800, 500);
    let resizes = t.shell(0).resizes.lock().unwrap()[before..].to_vec();
    assert!(resizes.len() <= 1, "resized more than once: {resizes:?}");
    // Same logical size, same font in points: about the same grid.
    let at_1x = grid(&t);
    assert!(at_1x.0.abs_diff(at_2x.0) <= 1 && at_1x.1.abs_diff(at_2x.1) <= 1);
}

#[test]
fn resizing_the_window_refits_the_grid_and_tells_the_shell() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    t.app.handle_resize(1200, 1000);
    let narrower = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    assert!(narrower < cols);
    let last = *t.shell(0).resizes.lock().unwrap().last().unwrap();
    assert_eq!(usize::from(last.0), narrower);
}

/// A new tab or split opens in the focused pane's folder, as other
/// terminals do; with no folder known, the choice is the domain's.
#[test]
fn new_tabs_and_splits_open_in_the_focused_panes_folder() {
    let Some(mut t) = TestApp::new() else { return };
    let here = std::env::temp_dir();
    assert_eq!(t.started_in(0), None, "the first shell: nothing to follow");

    // No folder reported yet: nothing is asked for.
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    assert_eq!(t.started_in(1), None);

    t.cd(1, &here);
    t.act(Action::SplitRight);
    assert_eq!(t.started_in(2), Some(here.clone()), "split");
    // The new pane has focus and has reported nothing yet: a tab
    // made from it opens where that pane was started.
    t.act(Action::NewTab);
    assert_eq!(t.started_in(3), Some(here.clone()));

    t.act(Action::PrevTab);
    t.act(Action::FocusPaneLeft);
    t.act(Action::NewTab);
    assert_eq!(t.started_in(4), Some(here), "tab");
    assert!(!t.notice(), "nothing to report");
}

/// A folder that is gone is said on screen, and the shell still
/// starts.
#[test]
fn a_new_pane_beside_a_vanished_folder_still_opens_and_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, std::path::Path::new("/no/such/flux/folder"));
    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2, "the split opened");
    assert_eq!(t.started_in(1), None);
    assert_eq!(
        t.notice_text(),
        "opened in the default folder — could not start in /no/such/flux/folder"
    );
}

/// A folder that is there but will not take a shell (closed to this
/// user): the shell starts in the default folder instead, and the
/// notice says so. The key used to do nothing but write to the log.
#[test]
fn a_folder_that_refuses_the_shell_falls_back_and_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    let here = std::env::temp_dir();
    t.cd(0, &here);
    *t.refuse.lock().unwrap() = Refuse::Folder(here.clone());

    t.act(Action::NewTab);
    assert_eq!(t.tabs(), 2, "the tab opened");
    assert_eq!(t.started_in(1), None, "in the default folder");
    assert!(
        t.notice_text()
            .starts_with("opened in the default folder — could not start in "),
        "{}",
        t.notice_text()
    );
}

/// When no shell can be started at all, the screen says so: a key
/// that does nothing is not an answer.
#[test]
fn a_tab_or_split_that_cannot_open_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    *t.refuse.lock().unwrap() = Refuse::Everything;

    t.act(Action::NewTab);
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.notice_text(), "could not open a new tab: no shells today");

    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 1);
    assert_eq!(
        t.notice_text(),
        "could not open a new split: no shells today"
    );
}

/// At the most tabs a new tab is refused: no shell starts, the tabs
/// stay as they were, and the notice says why. Nothing says the
/// shell "would not start" in its folder, which was never the
/// trouble, and the default folder is not tried. A split is not a
/// tab: it still opens.
#[test]
fn a_new_tab_past_the_most_tabs_starts_nothing_and_says_why() {
    let Some(mut t) = TestApp::new() else { return };
    for _ in 1..64 {
        t.app.new_tab();
    }
    assert_eq!(t.tabs(), 64);
    let spawned = t.shells.lock().unwrap().len();
    let here = std::env::temp_dir();
    // With no folder reported, then from a shell in a folder: the
    // way that used to try again in the default folder.
    for folder in [None, Some(&here)] {
        if let Some(folder) = folder {
            t.cd(spawned - 1, folder);
        }
        let ((), log) = flux_testlog::logged(|| t.act(Action::NewTab));
        assert_eq!(t.tabs(), 64);
        assert_eq!(t.shells.lock().unwrap().len(), spawned, "no shell started");
        assert!(
            log.iter()
                .all(|(_, line)| !line.contains("would not start")),
            "{log:?}"
        );
        assert_eq!(
            t.notice_text(),
            "could not open a new tab: 64 tabs are open, the most there may be"
        );
    }
    t.act(Action::SplitRight);
    assert_eq!(
        t.shells.lock().unwrap().len(),
        spawned + 1,
        "the split opened"
    );
}

/// A long or odd folder name does not push the message off the line.
#[test]
fn a_path_in_a_notice_is_kept_short_and_clean() {
    use crate::app::notice::short_path;
    let path = |text: &str| short_path(std::path::Path::new(text));
    assert_eq!(path("/tmp/a"), "/tmp/a");
    assert_eq!(path("/tmp/a\x1b[31m\nb"), "/tmp/a[31mb");
    let long = format!("/start/{}/end", "x".repeat(500));
    let short = path(&long);
    assert_eq!(short.chars().count(), 49);
    assert!(
        short.starts_with("/start/x") && short.ends_with("x/end"),
        "{short}"
    );
    assert!(short.contains('…'));
}

/// The gap between two panes is 14 points: 28 pixels on the 2x
/// screen these tests run on, and 14 once the window is on a 1x
/// screen. (It was 14 pixels on both.) The divider fills the gap,
/// and the second pane starts where it ends.
#[test]
fn the_gap_between_panes_goes_with_the_screens_scale() {
    let Some(mut t) = TestApp::new() else {
        return;
    };
    t.act(Action::SplitRight);
    let gap = |t: &TestApp| {
        let tab = t.app.term.mux.focused_tab().unwrap();
        let divider = tab.dividers()[0];
        let panes = tab.visible_panes();
        let (left, right) = (panes[0].viewport, panes[1].viewport);
        assert!(
            (divider.x - (left.x + left.width)).abs() < 0.01,
            "{divider:?}"
        );
        assert!(
            (right.x - (divider.x + divider.width)).abs() < 0.01,
            "{right:?}"
        );
        divider.width
    };
    assert!((t.app.view.screen.scale - 2.0).abs() < 0.01, "a 2x screen");
    assert!((gap(&t) - 28.0).abs() < 0.01, "at 2x: {}", gap(&t));
    t.app.view.screen.scale = 1.0;
    t.app.apply_window_layout();
    assert!((gap(&t) - 14.0).abs() < 0.01, "at 1x: {}", gap(&t));
}
