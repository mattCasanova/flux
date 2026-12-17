//! Tab groups from the keys: going between groups, starting one and
//! moving a tab to another, as each meets the find bar, the settings
//! page and a full window. The digit keys are in `digits`.

use std::ops::Range;

use crate::app::PopupState;
use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::{PROMPT, TestApp};

/// Group 1 holding tab 0; group 2, in front, holding tabs 1 and 2,
/// the last on screen. Tab `n`'s shell is shell `n`.
pub(super) fn two_groups() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::NewGroup);
    t.feed(1, PROMPT);
    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    assert_eq!(t.group_tabs(), [0..1, 1..3]);
    assert_eq!(t.current_tab(), 2);
    Some(t)
}

impl TestApp {
    /// Each group's tabs, as places in the list of tabs.
    pub(super) fn group_tabs(&self) -> Vec<Range<usize>> {
        let groups = self.app.term.mux.groups();
        groups.into_iter().map(|group| group.tabs).collect()
    }

    /// The id of the tab at `index`.
    pub(super) fn tab_id(&self, index: usize) -> u64 {
        self.app.term.mux.tabs[index].id
    }

    fn find_bar_open(&self) -> bool {
        matches!(self.app.overlays.popup, PopupState::Search)
    }
}

/// Going to a group shows the tab last in front there, puts the find
/// bar away (it was the other tab's), and lays that tab's panes out
/// in the window as it is now, though it changed size while they
/// were not shown.
#[test]
fn going_to_a_group_closes_the_find_bar_and_lays_its_tab_out() {
    let Some(mut t) = two_groups() else { return };
    t.app.select_tab(1);
    let before = t.focus_width();
    t.app.handle_resize(1200, 1000);
    let width = t.focus_width();
    assert!(width < before - 100.0, "{before} to {width}");
    let told = t.resize_count(0);
    t.act(Action::Find);
    assert!(t.find_bar_open());

    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0);
    assert!(!t.find_bar_open());
    assert!((t.focus_width() - width).abs() < 0.5, "laid out afresh");
    assert!(t.resize_count(0) > told, "its shell was told its new size");
    t.act(Action::Group2);
    assert_eq!(t.current_tab(), 1, "the tab last in front there");
    t.act(Action::NextGroup);
    assert_eq!(t.current_tab(), 0, "round from the last to the first");
    t.act(Action::PrevGroup);
    assert_eq!(t.current_tab(), 1);
}

/// A new group comes after the one in front, with a tab of its own,
/// on screen; the find bar goes with the tab it was for.
#[test]
fn a_new_group_follows_the_one_in_front() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::Group1);
    t.act(Action::Find);
    t.act(Action::NewGroup);
    assert_eq!(t.group_tabs(), [0..1, 1..2, 2..4]);
    assert_eq!(t.current_tab(), 1);
    assert_eq!(t.shells.lock().unwrap().len(), 4, "one shell started");
    assert!(!t.find_bar_open());
}

/// Moving the tab on screen to another group leaves it on screen with
/// its find bar open. The rows moved under a pointer that did not:
/// the one under it now is the moved tab's, and its close button is
/// the one that shows, and closes that tab.
#[test]
fn a_move_keeps_the_find_bar_and_the_close_button_under_the_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewGroup);
    t.act(Action::NewTab);
    t.app.select_tab(0);
    // Group 1 in front, its first tab on screen.
    assert_eq!((t.group_tabs(), t.current_tab()), (vec![0..2, 2..4], 0));
    let moving = t.tab_id(0);
    // Below the last of four rows: no row is there yet.
    let (x, y) = t.sidebar_entry(3);
    let below = y + f64::from(t.sidebar_row(3).height);
    t.move_to(x, below);
    assert!(t.app.sidebar.offers_nothing());
    t.act(Action::Find);
    // A viewport no layout would give: one laid out again loses it.
    let unlaid = flux_types::Rect::new(1.0, 2.0, 3.0, 4.0);
    t.app.term.mux.focused_pane_mut().unwrap().viewport = unlaid;
    let told = t.resize_count(0);

    t.act(Action::MoveTabNextGroup);
    assert_eq!(t.group_tabs(), [0..1, 1..4]);
    assert_eq!(t.tab_id(t.current_tab()), moving, "still on screen");
    assert!(t.find_bar_open(), "a move is not a switch");
    let viewport = t.app.term.mux.focused_pane().unwrap().viewport;
    assert_eq!(viewport, unlaid, "no pane laid out again");
    assert_eq!(t.resize_count(0), told, "its shell told nothing");
    assert_eq!(t.app.sidebar.hovered_row(), Some(4), "the moved tab's row");
    let (x, y) = t.sidebar_close_shown(4).expect("its close button");
    t.click(x, y);
    assert_eq!(t.tabs(), 3);
    assert!((0..3).all(|index| t.tab_id(index) != moving), "it closed");
}

/// A tab moved out of a group it was alone in ends that group: the
/// group it went to is in front, boxed with the tab in it.
#[test]
fn a_tab_moved_from_a_group_of_its_own_ends_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewGroup);
    t.act(Action::NewGroup);
    t.app.select_tab(0);
    let moving = t.tab_id(0);
    t.act(Action::MoveTabNextGroup);
    assert_eq!(t.group_tabs(), [0..2, 2..3], "the first group went");
    assert_eq!(t.app.term.mux.open_group(), Some(0));
    assert_eq!(t.tab_id(t.current_tab()), moving);
    assert_eq!(t.current_tab(), 1, "the end of the group it went to");
    let (list, ..) = t.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!(list.open_box, Some(0..3), "its row and two tabs");
}

/// A move while a selection is dragged across the sidebar leaves the
/// hover empty, as the pointer's own moves do then: no close button
/// comes back under the pointer.
#[test]
fn a_move_during_a_selection_drag_shows_no_close_button() {
    let Some(mut t) = two_groups() else { return };
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    let (x, y) = t.sidebar_entry(3);
    t.move_to(x, y);
    assert!(t.app.mouse.dragging(), "a selection is being dragged");
    assert!(t.app.sidebar.offers_nothing());
    t.act(Action::MoveTabPrevGroup);
    assert_eq!(t.group_tabs(), [0..2, 2..3]);
    assert!(t.app.sidebar.offers_nothing());
    assert!((0..4).all(|row| t.sidebar_close_shown(row).is_none()));
    t.mouse_up();
}

/// With the settings page in front, a move has no tab to move: it
/// declines (the page has the key) and nothing changes. Every other
/// group key leaves the page for a shell of the group it brings
/// forward, or of the new one.
#[test]
fn the_group_keys_on_the_settings_page() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::OpenSettings);
    for action in [Action::MoveTabNextGroup, Action::MoveTabPrevGroup] {
        assert!(!t.app.run_action(action), "{action:?} declines");
        t.act(action);
        assert!(t.app.term.settings_shown(), "{action:?} left the page");
        assert_eq!(t.group_tabs(), [0..1, 1..3], "{action:?} moved a tab");
    }
    // Behind the page is group 2's: the step goes round to group 1,
    // and from there back.
    let steps = [
        (Action::Group1, 0),
        (Action::NextGroup, 2),
        (Action::PrevGroup, 0),
        (Action::Group2, 2),
    ];
    for (action, shown) in steps {
        t.act(Action::OpenSettings);
        t.act(action);
        assert!(
            !t.app.term.settings_shown(),
            "{action:?} stayed on the page"
        );
        assert_eq!(t.current_tab(), shown, "{action:?}");
    }
    t.act(Action::OpenSettings);
    t.act(Action::NewGroup);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.group_tabs(), [0..1, 1..3, 3..4]);
    assert_eq!(t.current_tab(), 3);
}

/// At the most tabs, neither a new tab nor a new group starts a
/// shell; the groups stay as they were, and the notice says why.
#[test]
fn at_the_most_tabs_neither_key_starts_a_shell() {
    let Some(mut t) = two_groups() else { return };
    for _ in 3..64 {
        t.app.new_tab();
    }
    assert_eq!(t.tabs(), 64);
    let spawned = t.shells.lock().unwrap().len();
    for (action, what) in [(Action::NewTab, "tab"), (Action::NewGroup, "group")] {
        t.act(action);
        assert_eq!(t.shells.lock().unwrap().len(), spawned, "{action:?}");
        assert_eq!(t.group_tabs(), [0..1, 1..64], "{action:?}");
        assert_eq!(
            t.notice_text(),
            format!("could not open a new {what}: 64 tabs are open, the most there may be")
        );
    }
}

/// The window's title is the tab on screen's, as it was before there
/// were groups, and a group's name does not join it.
#[test]
fn the_window_title_is_the_tabs_alone() {
    let scratch = Scratch::new("group-title");
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, &scratch.folder("build"));
    assert_eq!(t.app.window_title(), "build");
    t.act(Action::NewGroup);
    t.cd(1, &scratch.folder("deploy"));
    assert!(t.app.term.mux.name_group(1, Some("sites".into())));
    assert_eq!(t.app.window_title(), "deploy");
    t.act(Action::Group1);
    assert_eq!(t.app.window_title(), "build");
}

/// Three groups, one tab each, the first open: with three, next and
/// previous go to different groups, where with two they meet.
fn three_groups() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::NewGroup);
    t.act(Action::NewGroup);
    t.act(Action::Group1);
    assert_eq!(t.group_tabs(), [0..1, 1..2, 2..3]);
    Some(t)
}

/// Next goes down the groups and previous up, each round the ends.
#[test]
fn next_and_previous_group_go_opposite_ways() {
    let Some(mut t) = three_groups() else { return };
    let open = |t: &TestApp| t.app.term.mux.open_group();
    t.act(Action::NextGroup);
    assert_eq!(open(&t), Some(1), "next from the first");
    t.act(Action::PrevGroup);
    assert_eq!(open(&t), Some(0), "previous from the second");
    t.act(Action::PrevGroup);
    assert_eq!(open(&t), Some(2), "previous from the first: the last");
}

/// A move to the next group puts the tab at the end of the group
/// below, and one to the previous group at the end of the one above,
/// round the ends.
#[test]
fn a_move_goes_to_the_next_or_previous_group() {
    let Some(mut t) = three_groups() else { return };
    t.act(Action::Group2);
    let moving = t.tab_id(1);
    t.act(Action::MoveTabNextGroup);
    assert_eq!(t.group_tabs(), [0..1, 1..3], "the second group went");
    assert_eq!(t.tab_id(2), moving, "at the end of the third");
    t.act(Action::MoveTabPrevGroup);
    assert_eq!(t.group_tabs(), [0..2, 2..3]);
    assert_eq!(t.tab_id(1), moving, "at the end of the first");
    t.act(Action::MoveTabPrevGroup);
    assert_eq!(t.group_tabs(), [0..1, 1..3], "round to the last");
    assert_eq!(t.tab_id(2), moving);
}
