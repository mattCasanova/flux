//! The digit keys, and the other group keys with one group. One
//! function says where digit N goes: with one group to the Nth tab, as
//! before there were groups; with more to the Nth group. The keys and
//! the sidebar's hints both follow it. Also the most groups there may
//! be, and a config that binds the go-to-tab keys there are no more.

use winit::keyboard::NamedKey;

use crate::keys::{Action, Chord, Keymap};

use super::group_rows::{hints, kinds};
use super::groups::two_groups;
use super::scratch::Scratch;
use super::test_app::{PROMPT, RUNNING, TestApp};

impl TestApp {
    /// The short chords of the first `n` digit keys, as rows show them.
    fn digit_hints(&self, n: usize) -> Vec<String> {
        let digits = Action::GROUPS.iter().take(n);
        digits.map(|digit| self.hint_of(*digit)).collect()
    }
}

/// With one group, digit 2 shows the second tab and a digit past the
/// last does nothing; the tab rows show the digits.
#[test]
fn with_one_group_digit_2_shows_the_second_tab() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    t.act(Action::Group2);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::Group9);
    assert_eq!(t.current_tab(), 1, "there is no ninth tab");
    assert_eq!(hints(&t.drawn_list().0), t.digit_hints(3));
}

/// With one group the digits count the rows of the list, as before
/// there were groups, not the group's shells alone: the settings
/// page's row, fourth after three shells, shows the fourth digit, and
/// that digit brings the page back from a shell.
#[test]
fn with_one_group_the_settings_row_has_its_digit_as_before_groups() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    t.act(Action::OpenSettings);
    assert_eq!(hints(&t.drawn_list().0), t.digit_hints(4));
    t.act(Action::Group1);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.current_tab(), 0);
    t.act(Action::Group4);
    assert!(t.app.term.settings_shown(), "the fourth row is the page's");
    assert_eq!(t.current_tab(), 3);
}

/// With two groups, digit 2 brings group 2 forward at the tab last in
/// front there, not the second tab; a digit past the last group does
/// nothing. The group rows show the digits, and no tab row does.
#[test]
fn with_two_groups_digit_2_brings_group_2_forward() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0);
    t.act(Action::Group2);
    assert_eq!(t.current_tab(), 2, "group 2's tab last in front");
    t.act(Action::Group3);
    assert_eq!(t.current_tab(), 2, "there is no third group");
    let (list, _) = t.drawn_list();
    assert_eq!(kinds(&list), ["group", "group", "tab", "tab"]);
    let mut shown = t.digit_hints(2);
    shown.extend([String::new(), String::new()]);
    assert_eq!(hints(&list), shown);
}

/// When the only tab of a group not in front closes, one group is
/// left, and the digits are the tabs' again: on the rows and on the
/// keys.
#[test]
fn from_two_groups_to_one_the_digits_go_back_to_the_tabs() {
    let Some(mut t) = two_groups() else { return };
    t.exit(0);
    let groups = t.group_tabs();
    assert_eq!((groups.len(), groups.first()), (1, Some(&(0..2))));
    let (list, _) = t.drawn_list();
    assert_eq!(kinds(&list), ["tab", "tab"]);
    assert_eq!(hints(&list), t.digit_hints(2));
    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0, "the first tab");
}

/// The same when a group's only tab is moved to the other group: one
/// group is left, the moved tab last in it and on screen, and the
/// digits are the tabs'.
#[test]
fn a_move_to_one_group_gives_the_digits_back_to_the_tabs() {
    let Some(mut t) = two_groups() else { return };
    t.app.select_tab(0);
    t.act(Action::MoveTabNextGroup);
    let groups = t.group_tabs();
    assert_eq!((groups.len(), groups.first()), (1, Some(&(0..3))));
    assert_eq!(t.current_tab(), 2, "the moved tab");
    let (list, _) = t.drawn_list();
    assert_eq!(kinds(&list), ["tab", "tab", "tab"]);
    assert_eq!(hints(&list), t.digit_hints(3));
    t.act(Action::Group1);
    assert_eq!(t.current_tab(), 0, "the first tab");
}

/// With nine groups a tenth is refused: no shell starts, in the
/// folder of the shell in front or any other, the groups and the tab
/// on screen stay as they were, and the notice says why.
#[test]
fn a_tenth_group_is_refused_with_a_notice() {
    let scratch = Scratch::new("tenth-group");
    let Some(mut t) = TestApp::new() else { return };
    for _ in 1..9 {
        t.act(Action::NewGroup);
    }
    let groups = t.group_tabs();
    assert_eq!(groups.len(), 9);
    t.cd(8, &scratch.folder("ninth"));
    let spawned = t.shells.lock().unwrap().len();

    let ((), log) = flux_testlog::logged(|| t.act(Action::NewGroup));
    assert_eq!(t.shells.lock().unwrap().len(), spawned);
    assert_eq!(t.group_tabs(), groups);
    assert_eq!(t.current_tab(), 8);
    let full = "9 groups are open, the most there may be";
    assert_eq!(
        t.notice_text(),
        format!("could not open a new group: {full}")
    );
    let warned = flux_testlog::at(&log, log::Level::Warn);
    assert!(warned.is_empty(), "tried in another folder: {warned:?}");
}

/// What a key did with one group: what the input box holds and
/// where its cursor is, then what reached a running program, and the
/// groups.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    input: String,
    cursor: usize,
    sent: String,
    groups: Vec<std::ops::Range<usize>>,
}

/// What `chord` does with one group, at a prompt with text typed and
/// the cursor two back, and then to a running program. In an app
/// whose `[keys]` unbind the actions `unbound`.
fn seen_after(chord: &Chord, unbound: &[Action]) -> Option<Seen> {
    let mut t = TestApp::bare_with(|config| {
        let names = unbound.iter().map(|action| action.name().to_string());
        config.keys.extend(names.map(|name| (name, String::new())));
    })?;
    t.app.new_tab();
    t.feed(0, PROMPT);
    t.type_text("echo hi");
    t.key(NamedKey::ArrowLeft);
    t.key(NamedKey::ArrowLeft);
    t.press_chord(chord);
    let (input, cursor) = (t.input(), t.cursor());

    t.feed(0, RUNNING);
    let before = t.written(0).len();
    t.press_chord(chord);
    Some(Seen {
        input,
        cursor,
        sent: t.written(0).split_off(before),
        groups: t.group_tabs(),
    })
}

/// With one group, the keys that step to another group or move a tab
/// to one have nothing to do, and are not taken: each goes on to the
/// prompt or the program just as it did before there were groups,
/// when nothing was bound to it. (On macOS a Cmd chord nothing takes
/// does nothing anywhere, so there only the moves, whose arrows the
/// input box reads, show it here; that the steps are not taken is
/// held by `at_a_fresh_prompt_only_what_has_nothing_to_act_on_declines`.)
#[test]
fn with_one_group_the_step_and_move_keys_go_on_as_before() {
    let declining = [
        Action::NextGroup,
        Action::PrevGroup,
        Action::MoveTabNextGroup,
        Action::MoveTabPrevGroup,
    ];
    let defaults = Keymap::defaults();
    for action in declining {
        let chord = defaults.chord_for(action).unwrap();
        let Some(now) = seen_after(chord, &[]) else {
            return;
        };
        let before = seen_after(chord, &declining).unwrap();
        assert_eq!(now, before, "{action:?}");
    }
}

/// A config that still binds the go-to-tab keys there are no more is
/// told so on screen, with the action that has the key now; its
/// entries change nothing.
#[test]
fn a_config_that_binds_tab_1_is_told_group_1_has_its_key() {
    let Some(mut t) = TestApp::bare_with(|config| {
        config.keys.insert("tab_1".into(), "ctrl+1".into());
        config.keys.insert("tab_2".into(), "ctrl+2".into());
    }) else {
        return;
    };
    t.app.new_tab();
    t.feed(0, PROMPT);
    t.app.report_retired_keys();
    assert_eq!(
        t.notice_text(),
        "[keys] tab_1 is no longer an action: its key goes to group_1 now (+1 more in the log)"
    );
    let defaults = Keymap::defaults();
    let digit = |keymap: &Keymap| keymap.chord_for(Action::Group1).cloned();
    assert_eq!(digit(&t.app.prefs.keymap), digit(&defaults));
}
