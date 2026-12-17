//! A name typed for a tab or a group in its row of the sidebar: what
//! the field takes, what ends it, and what is kept. Where the field
//! is drawn, and what gives way to it, are in `naming_rows`.

use flux_renderer::NameField;
use winit::event::WindowEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::KeyInput;
use crate::app::event_loop::Loop;
use crate::keys::Action;

use super::rerun::run;
use super::scratch::Scratch;
use super::test_app::{RUNNING, TestApp};

impl TestApp {
    /// The name field as last drawn, if one is.
    pub(super) fn name_field(&self) -> Option<NameField> {
        let (list, ..) = self.app.sidebar.last_drawn.as_ref()?;
        list.name_field.clone()
    }

    /// The field's text and where its text cursor is, as drawn.
    pub(super) fn field(&self) -> (String, usize) {
        let field = self.name_field().expect("a name field drawn");
        (field.text, field.caret)
    }

    /// Each tab's name, in order.
    pub(super) fn tab_names(&self) -> Vec<Option<String>> {
        let tabs = self.app.term.mux.tabs.iter();
        tabs.map(|tab| tab.name().map(str::to_owned)).collect()
    }

    /// Each group's name, in order.
    pub(super) fn group_names(&self) -> Vec<Option<String>> {
        let groups = self.app.term.mux.groups().into_iter();
        groups.map(|group| group.name.map(str::to_owned)).collect()
    }

    /// Run Rename tab or Rename group as a person does: neither has a
    /// key unless one is bound, so by its row in the menu bar.
    pub(super) fn rename(&mut self, action: Action) {
        self.pick_in_menu_bar(action);
    }

    /// Open the field with `action`, type `name`, then Enter.
    pub(super) fn name_by(&mut self, action: Action, name: &str) {
        self.rename(action);
        self.type_text(name);
        self.key(NamedKey::Enter);
    }

    /// Pick `action` in the menu bar, as a click there delivers it: no
    /// key of the same action has just run it, nor it the key.
    pub(super) fn pick_in_menu_bar(&mut self, action: Action) {
        self.app.menu.last_key_action = None;
        self.app.menu.last_menu_action = None;
        self.app.run_menu_action(action, self.app.now());
        self.app.menu.last_menu_action = None;
    }
}

/// Rename tab, type, Enter: the tab has the name, shown in its row
/// and the window's title, the session is due to be saved and is, and
/// the next launch brings the name back. The field is gone. Fails on
/// a name not stored, not shown, or stored and not saved.
#[test]
fn a_tab_named_is_kept_saved_and_back_at_launch() {
    let scratch = Scratch::new("tab-name");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    t.settle();
    t.name_by(Action::RenameTab, "api");
    assert!(!t.app.sidebar.is_naming());
    assert_eq!(t.tab_names(), [None, Some("api".into())]);
    assert_eq!(t.drawn_entries()[1].title, "api");
    assert_eq!(t.app.window_title(), "api");
    assert!(t.app.term.session_save_due.is_some(), "to be saved");
    t.settle();
    assert!(scratch.saved().contains("name = \"api\""));
    t.quit();
    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tab_names(), [None, Some("api".into())]);
}

/// Rename group, type, Enter: the group in front has the name, drawn
/// in its row and saved; the window's title is the tab's alone.
#[test]
fn a_group_named_is_kept_and_saved_and_not_the_window_title() {
    let scratch = Scratch::new("group-name");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewGroup);
    t.settle();
    t.name_by(Action::RenameGroup, "sites");
    assert_eq!(t.group_names(), [None, Some("sites".into())]);
    let (list, ..) = t.app.sidebar.last_drawn.clone().unwrap();
    let named = |row: &flux_renderer::SidebarRow| match row {
        flux_renderer::SidebarRow::Group(group) => group.name == "sites",
        flux_renderer::SidebarRow::Tab(_) => false,
    };
    assert!(list.rows.iter().any(named), "{list:?}");
    assert!(!t.app.window_title().contains("sites"));
    t.settle();
    assert!(scratch.saved().contains("name = \"sites\""));
}

/// What is typed into the field, pasted into it, kept with Enter or
/// dropped with Esc never reaches the shell, the input box or the
/// command history: Up at the prompt after it brings back the command
/// run before. Fails on a field fed through the prompt's keys or its
/// line taken.
#[test]
fn nothing_typed_reaches_the_shell_the_box_or_the_history() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "ls");
    let sent = t.written(0);
    t.holding_text("pasted");
    t.rename(Action::RenameTab);
    t.type_text("api ");
    t.act(Action::Paste);
    t.key(NamedKey::Enter);
    assert_eq!(t.tab_names(), [Some("api pasted".into())]);
    t.rename(Action::RenameTab);
    t.type_text("x");
    t.key(NamedKey::Escape);
    assert_eq!(t.written(0), sent, "the shell was sent nothing more");
    assert_eq!(t.input(), "");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls", "the history has no name in it");
}

/// Up and Down recall no command into the field; Tab, the page keys
/// and a function key type nothing, though macOS gives each a
/// character. The field is as it was. Fails on the prompt's Up
/// reached, or a key's private character typed.
#[test]
fn up_and_the_keys_that_type_nothing_leave_the_field_as_it_was() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "ls");
    t.rename(Action::RenameTab);
    t.type_text("ab");
    for key in [
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
        NamedKey::Tab,
        NamedKey::PageUp,
        NamedKey::PageDown,
        NamedKey::F5,
    ] {
        t.key(key);
        assert_eq!(t.field(), ("ab".into(), 2), "{key:?}");
    }
    assert_eq!(t.input(), "");
}

/// Enter held a moment too long, or Esc: the press ends the naming,
/// and the system's repeats of it do nothing, to anything, until the
/// key is let go, Shift pressed in between or not: the line waiting
/// in the box is not run. Pressed again, Enter runs the line. Fails
/// on a repeat that goes on to the prompt.
#[test]
fn the_key_that_closes_the_field_is_spent_until_let_go() {
    for (end, text) in [(NamedKey::Enter, "\r"), (NamedKey::Escape, "\x1b")] {
        let Some(mut t) = TestApp::new() else { return };
        t.type_text("make build");
        t.rename(Action::RenameTab);
        t.type_text("api");
        t.key(end);
        let mut held = KeyInput::new(Key::Named(end), Key::Named(end), Some(text));
        held.repeat = true;
        t.app.handle_keyboard(&held);
        t.key(NamedKey::Shift);
        t.app.handle_keyboard(&held);
        let left = (t.input(), t.written(0));
        assert_eq!(left, ("make build".into(), String::new()), "{end:?}");
        t.key(NamedKey::Enter);
        assert_eq!(t.written(0), "make build\r", "{end:?}");
    }
}

/// Option held types the character it makes, as it does on many
/// layouts for accents and `@ { |`: Option+G is "©" here. Fails on a
/// field that takes Option for a chord, and types nothing.
#[test]
fn option_held_types_its_character() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameTab);
    t.type_text("a");
    t.chord(ModifiersState::ALT, Key::Character("©".into()));
    assert_eq!(t.field(), ("a©".into(), 2));
}

/// How the names of tabs, or of groups, are read.
type Names = fn(&TestApp) -> Vec<Option<String>>;

/// Esc stores nothing, for a tab and for a group, whether it had a
/// name before or not. Fails on a name kept by Esc.
#[test]
fn esc_changes_nothing_for_a_tab_or_a_group() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewGroup);
    let ways: [(Action, Names); 2] = [
        (Action::RenameTab, TestApp::tab_names),
        (Action::RenameGroup, TestApp::group_names),
    ];
    for (action, names) in ways {
        t.rename(action);
        t.type_text("dropped");
        t.key(NamedKey::Escape);
        assert_eq!(names(&t), [None, None], "{action:?}");
        t.name_by(action, "kept");
        t.rename(action);
        assert_eq!(t.field(), ("kept".into(), 4), "the name to begin with");
        t.type_text("dropped");
        t.key(NamedKey::Escape);
        assert_eq!(names(&t), [None, Some("kept".into())], "{action:?}");
    }
}

/// A name emptied gives back the default, stored as no name: by Cmd
/// or Ctrl with Backspace, which empties the field at once, and by
/// Backspace a character at a time. Fails on an empty name stored.
#[test]
fn an_empty_name_gives_back_the_default() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewGroup);
    for held in [ModifiersState::SUPER, ModifiersState::CONTROL] {
        t.name_by(Action::RenameTab, "api");
        t.rename(Action::RenameTab);
        t.chord(held, Key::Named(NamedKey::Backspace));
        assert_eq!(t.field(), (String::new(), 0), "{held:?}");
        t.key(NamedKey::Enter);
        assert_eq!(t.tab_names(), [None, None], "{held:?}");
    }
    t.name_by(Action::RenameGroup, "web");
    t.rename(Action::RenameGroup);
    t.rub_out(3);
    t.key(NamedKey::Enter);
    assert_eq!(t.group_names(), [None, None]);
}

/// The field holds 64 characters and no more, typed or pasted; what
/// is seen is what is kept. Backspace makes room again. Fails on a
/// field that grows past 64, or a name cut behind the person's back.
#[test]
fn the_field_stops_at_64_characters() {
    let Some(mut t) = TestApp::new() else { return };
    let seventy = "n".repeat(70);
    let most = flux_mux::MOST_NAME_CHARS;
    t.rename(Action::RenameTab);
    t.type_text(&seventy);
    assert_eq!(t.field(), ("n".repeat(most), most));
    t.rub_out(1);
    t.type_text("é");
    t.key(NamedKey::Enter);
    let kept = format!("{}é", "n".repeat(most - 1));
    assert_eq!(t.tab_names(), [Some(kept)]);
    t.holding_text(&seventy);
    t.rename(Action::RenameTab);
    t.chord(ModifiersState::SUPER, Key::Named(NamedKey::Backspace));
    t.act(Action::Paste);
    assert_eq!(t.field(), ("n".repeat(most), most));
}

/// The text cursor moves, and edits where it is, by characters, a
/// wide one and an accented one among them: Left then a letter puts
/// it before the last; Home and Delete take the first; End and
/// Backspace the last. Fails on a cursor kept at the end.
#[test]
fn the_caret_moves_and_edits_in_the_middle() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameTab);
    t.type_text("é漢c");
    t.key(NamedKey::ArrowLeft);
    t.type_text("x");
    assert_eq!(t.field(), ("é漢xc".into(), 3));
    t.key(NamedKey::Home);
    t.key(NamedKey::Delete);
    assert_eq!(t.field(), ("漢xc".into(), 0));
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.field(), ("漢xc".into(), 1));
    t.key(NamedKey::End);
    t.key(NamedKey::Backspace);
    assert_eq!(t.field(), ("漢x".into(), 2));
}

/// A paste puts the board's text in at the cursor: its first line
/// only, whatever ends it, less control characters; by the key, by
/// the menu bar, and by the menu bar with no key bound. The shell and
/// the box get nothing. A line or paragraph separator typed, not
/// pasted, is dropped, as a newline typed is. Fails on a paste that
/// reaches the prompt, lines joined, a keyless paste that does
/// nothing, or a line break typed into a name.
#[test]
fn a_paste_goes_into_the_field_its_first_line_only() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameTab);
    t.type_text("a\u{2028}b\u{2029}c");
    assert_eq!(t.field(), ("abc".into(), 3), "typed");
    t.key(NamedKey::Escape);
    let breaks = [
        "one\ntwo",
        "one\r\ntwo",
        "one\u{85}two",
        "one\u{2028}two",
        "one\u{2029}two",
    ];
    for board in breaks {
        t.holding_text(board);
        t.rename(Action::RenameTab);
        t.act(Action::Paste);
        assert_eq!(t.field(), ("one".into(), 3), "{board:?}");
        t.key(NamedKey::Escape);
    }
    t.holding_text("a\tb\x07c");
    t.rename(Action::RenameTab);
    t.pick_in_menu_bar(Action::Paste);
    assert_eq!(t.field(), ("abc".into(), 3), "from the menu bar");
    t.key(NamedKey::Escape);
    t.rebind(&[("paste", "")]);
    t.rename(Action::RenameTab);
    t.pick_in_menu_bar(Action::Paste);
    assert_eq!(t.field(), ("abc".into(), 3), "with no key");
    assert_eq!((t.input(), t.written(0)), (String::new(), String::new()));
}

/// While the field is open no other action runs, by its chord or by
/// the menu bar, with a key bound or none: no tab, no overlay, no
/// settings page, the sidebar stays, and re-run puts no line back.
/// The field keeps its text. Split's chord is Cmd+Enter, and Enter
/// with any modifiers keeps the name: no pane is split. Fails on any
/// that gets through.
#[test]
fn no_action_runs_behind_the_field() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "ls");
    let sent = t.written(0);
    t.rename(Action::RenameTab);
    t.type_text("api");
    let actions = [
        Action::NewTab,
        Action::CommandPalette,
        Action::ToggleSidebar,
        Action::OpenSettings,
        Action::RerunBlock,
    ];
    for action in actions {
        t.act(action);
        t.pick_in_menu_bar(action);
        let still = (t.tabs(), t.overlay(), t.app.sidebar.visible);
        assert_eq!(still, (1, false, true), "{action:?}");
        assert!(!t.app.term.settings_shown(), "{action:?}");
        assert_eq!(t.field(), ("api".into(), 3), "{action:?}");
    }
    assert_eq!((t.input(), t.written(0)), (String::new(), sent));
    t.rebind(&[("new_tab", "")]);
    for keyless in [Action::NewTab, Action::RenameGroup, Action::RenameTab] {
        t.pick_in_menu_bar(keyless);
        assert_eq!((t.tabs(), t.field()), (1, ("api".into(), 3)), "{keyless:?}");
    }
    t.act(Action::SplitRight);
    assert_eq!((t.panes(), t.tab_names()), (1, vec![Some("api".into())]));
}

/// Quit goes through the field, by its key and by the menu bar: the
/// name half typed is dropped, as by Esc, and Flux quits or asks.
/// Fails on a Quit the field swallows, or a half-typed name kept.
#[test]
fn quit_drops_the_name_and_goes_on() {
    for by_menu in [false, true] {
        let Some(mut t) = TestApp::new() else { return };
        t.rename(Action::RenameTab);
        t.type_text("half");
        if by_menu {
            t.pick_in_menu_bar(Action::Quit);
        } else {
            t.act(Action::Quit);
        }
        assert!(t.app.quitting, "idle: quits at once");
        assert!(!t.app.sidebar.is_naming());
        assert_eq!(t.tab_names(), [None]);
    }
}

/// With a command running Quit asks first. By its key, by its row in
/// the menu bar, and by the window's close button alike, it drops the
/// name half typed before it asks, so Esc on the question leaves no
/// field open under it. Fails on a road to Quit that leaves the field
/// open.
#[test]
fn every_road_to_quit_drops_the_name_before_it_asks() {
    for road in ["key", "menu bar", "close button"] {
        let Some(mut t) = TestApp::new() else { return };
        t.feed(0, RUNNING);
        t.rename(Action::RenameTab);
        t.type_text("half");
        match road {
            "key" => t.act(Action::Quit),
            "menu bar" => t.pick_in_menu_bar(Action::Quit),
            _ => assert_eq!(t.app.on_window_event(WindowEvent::CloseRequested), Loop::Go),
        }
        assert!(t.app.asking_to_quit(), "{road}");
        assert!(!t.app.sidebar.is_naming(), "{road}");
        t.key(NamedKey::Escape);
        assert!(
            !t.app.asking_to_quit() && t.name_field().is_none(),
            "{road}"
        );
        assert_eq!(t.tab_names(), [None], "{road}");
    }
}

/// While a program has the keys the menu row still opens the field,
/// and so does a chord a person has bound to it; nothing typed into
/// the field reaches the program. Re-run block's row, which says why
/// it does nothing while a program has the keys, says nothing behind
/// the field, with its key or with none. Fails on keys that go on to
/// the program, or a row that speaks from behind the field.
#[test]
fn while_a_program_has_the_keys_the_field_has_them_instead() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h");
    let sent = t.written(0);
    t.name_by(Action::RenameTab, "vim");
    assert_eq!(t.tab_names(), [Some("vim".into())]);
    t.rebind(&[("rename_tab", "cmd+i")]);
    t.act(Action::RenameTab);
    t.type_text("2");
    t.pick_in_menu_bar(Action::RerunBlock);
    t.rebind(&[("rename_tab", "cmd+i"), ("rerun_block", "")]);
    t.pick_in_menu_bar(Action::RerunBlock);
    assert!(!t.notice(), "no row speaks behind the field");
    t.key(NamedKey::Enter);
    assert_eq!(t.tab_names(), [Some("vim2".into())]);
    assert_eq!(t.written(0), sent);
}
