//! The sidebar with groups: a row for each group, the open group's
//! tabs boxed under its row, and what the keys, the pointer, the card
//! and the marks make of rows that are not all tabs.

use flux_renderer::{SidebarList, SidebarRow, TabStatus};
use flux_types::num;

use crate::app::PopupState;
use crate::keys::Action;

use super::groups::two_groups;
use super::scratch::Scratch;
use super::test_app::{RUNNING, TestApp, finished};

impl TestApp {
    /// The sidebar's list as last drawn, and its focused row.
    pub(super) fn drawn_list(&self) -> (SidebarList, usize) {
        let (list, focused, ..) = self
            .app
            .sidebar
            .last_drawn
            .clone()
            .expect("a sidebar drawn");
        (list, focused)
    }

    /// The short chord bound to `action`, as a row's far end shows it.
    pub(super) fn hint_of(&self, action: Action) -> String {
        let chord = self.app.prefs.keymap.chord_for(action).unwrap();
        chord.to_symbols()
    }

    /// Press the middle of row `row`.
    fn click_row(&mut self, row: usize) {
        let (x, y) = self.sidebar_entry(row);
        self.click(x, y);
    }
}

/// Each row's kind, top to bottom.
pub(super) fn kinds(list: &SidebarList) -> Vec<&'static str> {
    let kind = |row: &SidebarRow| match row {
        SidebarRow::Tab(_) => "tab",
        SidebarRow::Group(_) => "group",
    };
    list.rows.iter().map(kind).collect()
}

/// Each row's hint, top to bottom.
pub(super) fn hints(list: &SidebarList) -> Vec<String> {
    let hint = |row: &SidebarRow| match row {
        SidebarRow::Tab(entry) => entry.hint.clone(),
        SidebarRow::Group(group) => group.hint.clone(),
    };
    list.rows.iter().map(hint).collect()
}

/// Each group row's name, count and mark, top to bottom.
fn groups(list: &SidebarList) -> Vec<(String, usize, TabStatus)> {
    let group = |row: &SidebarRow| match row {
        SidebarRow::Group(group) => Some((group.name.clone(), group.count, group.mark)),
        SidebarRow::Tab(_) => None,
    };
    list.rows.iter().filter_map(group).collect()
}

/// A group's row shows its name ("Group 2" until it has one), its
/// count and the digit key that brings it forward. With two groups
/// the digits are the groups': no tab's row has one, nor the page's.
#[test]
fn each_row_shows_the_key_that_goes_to_it() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::OpenSettings);
    let (list, _) = t.drawn_list();
    let shown = if cfg!(target_os = "macos") {
        ["⌘1", "⌘2", "", "", ""]
    } else {
        ["Alt+1", "Alt+2", "", "", ""]
    };
    assert_eq!(hints(&list), shown);
    let idle = TabStatus::Idle;
    let named = |name: &str, count| (name.to_string(), count, idle);
    assert_eq!(groups(&list), [named("Group 1", 1), named("Group 2", 2)]);
    assert!(t.app.term.mux.name_group(0, Some("flux".into())));
    t.app.update_sidebar();
    assert_eq!(groups(&t.drawn_list().0)[0], named("flux", 1));
}

/// A press on a tab's row shows that tab; on the open group's row it
/// does nothing; on a closed group's row it brings that group
/// forward, at the tab last in front there. The close button of the
/// first tab under a group's row closes that tab.
#[test]
fn a_press_on_each_kind_of_row() {
    let Some(mut t) = two_groups() else { return };
    let kept = [t.tab_id(0), t.tab_id(2)];
    assert_eq!(kinds(&t.drawn_list().0), ["group", "group", "tab", "tab"]);
    t.click_row(2);
    assert_eq!(t.current_tab(), 1, "the first tab under group 2's row");
    t.click_row(1);
    assert_eq!(t.current_tab(), 1, "the open group's row");
    t.click_row(0);
    assert_eq!(t.current_tab(), 0, "a closed group comes forward");
    assert_eq!(kinds(&t.drawn_list().0), ["group", "tab", "group"]);
    t.click_row(2);
    assert_eq!(t.current_tab(), 1, "group 2's tab last in front");

    // Where that press put group 2's first tab under the pointer, the
    // pointer offers nothing until it has moved.
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    let (x, y) = t.sidebar_close(2);
    t.click(x, y);
    assert_eq!(t.tabs(), 2);
    assert_eq!([t.tab_id(0), t.tab_id(1)], kept, "tab 1 closed");
}

/// With a shell of the open group on screen, a press on that group's
/// row changes nothing: not the tab on screen (the group's second),
/// not its find bar.
#[test]
fn the_open_groups_row_does_nothing_with_its_shell_in_front() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::Find);
    t.click_row(1);
    assert_eq!(t.current_tab(), 2, "not the group's first tab");
    assert!(matches!(t.app.overlays.popup, PopupState::Search));
}

/// With the settings page in front, a press on the open group's row
/// leaves the page for the group's tab last in front, as the group's
/// key does.
#[test]
fn the_open_groups_row_leaves_the_settings_page() {
    let Some(mut t) = two_groups() else { return };
    t.app.select_tab(1);
    t.act(Action::OpenSettings);
    assert_eq!(kinds(&t.drawn_list().0)[1], "group", "group 2's row");
    t.click_row(1);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.current_tab(), 1);
    t.act(Action::OpenSettings);
    t.act(Action::Group2);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.current_tab(), 1, "the key goes to the same tab");
}

/// Two group rows above the open group's tabs move nothing by a row:
/// the focused row is the tab on screen's, and the hovered tab's
/// card, its place and its close button are its own. A group's row
/// has neither card nor close button.
#[test]
fn group_rows_above_shift_nothing_by_a_row() {
    let scratch = Scratch::new("group-card");
    let Some(mut t) = two_groups() else { return };
    for (shell, name) in ["zero", "one", "two"].into_iter().enumerate() {
        t.cd(shell, &scratch.folder(name));
    }
    assert_eq!(t.drawn_list().1, 3, "the tab on screen's row");
    for (row, folder) in [(2, "/one"), (3, "/two")] {
        let (x, y) = t.sidebar_entry(row);
        t.move_to(x, y);
        assert_eq!(t.app.sidebar.hovered_row(), Some(row));
        let (card, _, top) = t.app.sidebar.last_card.clone().expect("a card");
        let says = |line: &flux_renderer::CardLine| line.text.ends_with(folder);
        assert!(card.lines.iter().any(says), "row {row}: {card:?}");
        let row_top = num::i64_from_f64(f64::from(t.sidebar_row(row).y));
        assert_eq!(i64::from(top), row_top, "level with row {row}");
        assert!(t.sidebar_close_shown(row).is_some(), "row {row}");
        assert!(t.sidebar_close_shown(row - 1).is_none(), "row {row}");
    }
    for row in [0, 1] {
        let (x, y) = t.sidebar_entry(row);
        t.move_to(x, y);
        assert_eq!(t.app.sidebar.hovered_row(), Some(row));
        assert!(t.app.sidebar.last_card.is_none(), "group row {row}");
        assert!(t.sidebar_close_shown(row).is_none(), "group row {row}");
    }
}

/// The settings page is in no group: its row comes after every group
/// and is never inside the open group's box.
#[test]
fn a_page_is_never_inside_the_box() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::OpenSettings);
    let (list, focused) = t.drawn_list();
    assert_eq!(kinds(&list), ["group", "group", "tab", "tab", "tab"]);
    assert_eq!(list.open_box, Some(1..4), "group 2's row and its tabs");
    assert_eq!(focused, 4, "the page's row");
    t.act(Action::Group1);
    t.act(Action::OpenSettings);
    let (list, focused) = t.drawn_list();
    assert_eq!(kinds(&list), ["group", "tab", "group", "tab"]);
    assert_eq!(list.open_box, Some(0..2));
    assert_eq!(focused, 3);
}

/// With one group, unnamed, the rows are the tabs as they always
/// were: no group row, no box, the focused row the tab on screen's,
/// a digit on each of the first nine, the settings page's row among
/// them. Once the one group has a name it has a row, and its tabs a
/// box; the digits are still the tabs', and the group's row has none.
#[test]
fn with_one_unnamed_group_the_rows_are_the_tabs() {
    let Some(mut t) = TestApp::new() else { return };
    for _ in 1..10 {
        t.act(Action::NewTab);
    }
    t.act(Action::Group3);
    let (list, focused) = t.drawn_list();
    let keys = Action::GROUPS.map(|digit| t.hint_of(digit));
    let tenth = String::new();
    assert_eq!(
        hints(&list),
        keys.iter().chain([&tenth]).cloned().collect::<Vec<_>>()
    );
    assert_eq!(list, SidebarList::of_tabs(t.drawn_entries()));
    assert_eq!(focused, 2);

    for _ in 1..10 {
        t.act(Action::CloseTab);
    }
    t.act(Action::OpenSettings);
    let [first, second] = [Action::Group1, Action::Group2].map(|digit| t.hint_of(digit));
    assert_eq!(hints(&t.drawn_list().0), [first.clone(), second.clone()]);
    assert!(t.app.term.mux.name_group(0, Some("flux".into())));
    t.app.update_sidebar();
    let (list, _) = t.drawn_list();
    assert_eq!(kinds(&list), ["group", "tab", "tab"]);
    assert_eq!(list.open_box, Some(0..2));
    assert_eq!(hints(&list), [String::new(), first, second]);
}

/// A closed group's row carries the strongest mark among its tabs,
/// until the tab that has it is shown; the open group's row carries
/// none, its tabs' own rows being on show.
#[test]
fn a_closed_groups_row_carries_its_strongest_mark() {
    let Some(mut t) = two_groups() else { return };
    let marks = |t: &TestApp| -> Vec<TabStatus> {
        let rows = groups(&t.drawn_list().0);
        rows.into_iter().map(|(.., mark)| mark).collect()
    };
    t.feed(0, b"\x07");
    assert_eq!(marks(&t), [TabStatus::Bell, TabStatus::Idle]);
    t.feed(1, RUNNING);
    t.feed(1, &finished(2));
    assert_eq!(marks(&t), [TabStatus::Bell, TabStatus::Idle], "open");

    t.act(Action::Group1);
    assert_eq!(t.app.term.mux.tabs[0].attention, None, "the bell seen");
    assert_eq!(marks(&t), [TabStatus::Idle, TabStatus::Failed]);
    t.feed(2, b"\x07");
    assert_eq!(
        marks(&t),
        [TabStatus::Idle, TabStatus::Failed],
        "over a bell"
    );
    t.act(Action::Group2);
    t.act(Action::Group1);
    assert_eq!(marks(&t), [TabStatus::Idle, TabStatus::Failed], "not seen");
    t.app.select_tab(1);
    t.act(Action::Group1);
    assert_eq!(marks(&t), [TabStatus::Idle, TabStatus::Idle]);
}
