//! A file dropped on the window: its path, as a shell reads it back,
//! where typing would go; and nowhere while something else has the
//! keys. No file is made or read: a dropped path is only a name.

use std::path::PathBuf;

use flux_testlog::logged;
use log::Level;
use winit::event::WindowEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// A name with a blank, which the shell would read as two.
pub(super) const PHOTO: &str = "/tmp/my photo.png";
/// [`PHOTO`] as typed with no quote open, and its space.
pub(super) const PHOTO_TYPED: &str = "/tmp/my\\ photo.png ";
/// Another, and as typed.
pub(super) const NOTES: &str = "/tmp/old notes.txt";
pub(super) const NOTES_TYPED: &str = "/tmp/old\\ notes.txt ";

impl TestApp {
    /// `path` is dropped on the window, as winit says it.
    pub(super) fn drop_file(&mut self, path: &str) {
        self.app
            .on_window_event(WindowEvent::DroppedFile(PathBuf::from(path)));
    }

    /// Run `command` at the prompt of shell 0, to its end.
    pub(super) fn ran(&mut self, command: &str) {
        self.type_text(command);
        self.key(NamedKey::Enter);
        self.feed(0, RUNNING);
        self.feed(0, &finished(0));
        self.feed(0, PROMPT);
    }
}

/// The lines the log has of drops that were refused.
fn refusals(log: &[(Level, String)]) -> Vec<&str> {
    flux_testlog::at(log, Level::Info)
        .into_iter()
        .filter(|line| line.starts_with("files dropped or pasted"))
        .collect()
}

/// At the prompt the path goes into the box at the cursor, escaped
/// and with a space after it, as one edit: one undo takes it all
/// back. The shell is sent nothing.
#[test]
fn a_drop_at_the_prompt_is_typed_into_the_box_as_one_edit() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("open ");
    t.drop_file(PHOTO);
    assert_eq!(t.input(), format!("open {PHOTO_TYPED}"));
    assert_eq!(t.cursor(), t.input().len());
    assert_eq!(t.written(0), "");
    t.act(Action::Undo);
    assert_eq!(t.input(), "open ");
}

/// A quote the user opened is closed after the path, also where
/// completion names no word: the line before the cursor is read.
#[test]
fn a_drop_closes_the_quote_open_at_the_cursor() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("FILE=\"");
    t.drop_file(PHOTO);
    assert_eq!(t.input(), "FILE=\"/tmp/my photo.png\" ");
}

/// With the cursor moved back inside a quote the user has closed,
/// the path goes in that quote and the cursor stays before the user's
/// mark; a second path closes it and opens another. Enter runs both.
#[test]
fn a_drop_into_a_closed_quote_leaves_the_users_mark_to_close_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("cat \"\"");
    t.key(NamedKey::ArrowLeft);
    t.drop_file(PHOTO);
    assert_eq!(t.input(), format!("cat \"{PHOTO}\""));
    assert_eq!(t.cursor(), t.input().len() - 1);
    t.drop_file(NOTES);
    assert_eq!(t.input(), format!("cat \"{PHOTO}\" \"{NOTES}\""));
    assert_eq!(t.cursor(), t.input().len() - 1);
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), format!("cat \"{PHOTO}\" \"{NOTES}\"\r"));
}

/// After a backtick the box's quote is not known: a name that is not
/// plain is refused with a notice that says so, and a plain one is
/// typed as it is.
#[test]
fn after_a_backtick_only_a_plain_name_is_dropped() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("echo `cat ");
    let ((), log) = logged(|| t.drop_file("`id`"));
    assert_eq!(t.input(), "echo `cat ");
    assert_eq!(t.notice_text(), "that file's name cannot be typed here");
    assert_eq!(
        flux_testlog::at(&log, Level::Info),
        [
            "\"`id`\" is not pasted: the line holds a backtick or `$'`, after which only a plain name is typed"
        ]
    );
    t.drop_file("/tmp/a.png");
    assert_eq!(t.input(), "echo `cat /tmp/a.png ");
}

/// Two files dropped land in the order they came, each its own word.
#[test]
fn two_drops_land_in_order_each_a_word() {
    let Some(mut t) = TestApp::new() else { return };
    t.drop_file(PHOTO);
    t.drop_file(NOTES);
    assert_eq!(t.input(), format!("{PHOTO_TYPED}{NOTES_TYPED}"));
}

/// Under a running program the path is a paste, spelled as a shell
/// reads it: in the bracketed-paste marks while the program asks for
/// them, bare when it does not. The box stays empty.
#[test]
fn a_drop_on_a_program_is_a_paste_in_its_marks_when_it_asks() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("claude");
    t.key(NamedKey::Enter);
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?2004h");
    let marked = t.sent_by(|t| t.drop_file(PHOTO));
    assert_eq!(marked, format!("\x1b[200~{PHOTO_TYPED}\x1b[201~"));
    t.feed(0, b"\x1b[?2004l");
    assert_eq!(t.sent_by(|t| t.drop_file(PHOTO)), PHOTO_TYPED);
    assert_eq!(t.input(), "");
}

/// A name with a line break, an escape or another control character
/// is refused, at the prompt and under a program: nothing is typed or
/// sent, the log says why, and a notice says so.
#[test]
fn a_name_that_cannot_be_typed_is_refused_with_a_notice() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ls ");
    let ((), log) = logged(|| t.drop_file("/tmp/a\nid"));
    assert_eq!(t.input(), "ls ");
    assert_eq!(t.written(0), "");
    assert_eq!(t.notice_text(), "that file's name cannot be typed");
    let said = flux_testlog::at(&log, Level::Info);
    assert_eq!(
        said,
        ["\"/tmp/a\\nid\" is not pasted: its name is not text, or holds a control character"]
    );

    t.key(NamedKey::Enter);
    t.feed(0, RUNNING);
    for name in ["/tmp/a\nid", "/tmp/a\x1b[201~id", "/tmp/a\rid"] {
        assert_eq!(t.sent_by(|t| t.drop_file(name)), "", "{name:?}");
    }
}

/// Under the shortcut sheet, the palette, the theme picker and the
/// quit dialog a drop is refused: one line in the log, and no
/// notice, which the scrim would hide. Nothing behind changes.
#[test]
fn a_drop_under_an_overlay_is_refused_with_no_notice() {
    for open in [
        Action::ShowShortcuts,
        Action::CommandPalette,
        Action::PickTheme,
        Action::Quit,
    ] {
        let Some(mut t) = TestApp::new() else { return };
        t.type_text("ls ");
        if open == Action::Quit {
            // Something runs: quitting asks.
            t.feed(0, RUNNING);
        }
        t.act(open);
        assert!(t.overlay(), "{open:?}");
        let sent = t.written(0);
        let ((), log) = logged(|| t.drop_file(PHOTO));
        assert_eq!(
            refusals(&log),
            ["files dropped or pasted under an overlay are refused: nothing behind one may change"],
            "{open:?}"
        );
        t.key(NamedKey::Escape);
        assert!(!t.overlay(), "{open:?}");
        assert!(!t.notice(), "{open:?}");
        assert_eq!(t.input(), "ls ", "{open:?}");
        assert_eq!(t.written(0), sent, "{open:?}");
    }
}

/// With the settings page or the find bar in front, which take the
/// keys and hide no notice, a drop is refused and a notice says what
/// to close. The shell behind keeps its box and is sent nothing.
#[test]
fn a_drop_on_the_settings_page_or_the_find_bar_is_refused_with_a_notice() {
    for (open, in_front) in [
        (Action::OpenSettings, "the settings page"),
        (Action::Find, "the find bar"),
    ] {
        let Some(mut t) = TestApp::new() else { return };
        t.type_text("ls ");
        t.act(open);
        let ((), log) = logged(|| t.drop_file(PHOTO));
        let line =
            format!("files dropped or pasted with {in_front} open are refused: it has the keys");
        assert_eq!(refusals(&log), [line.as_str()]);
        assert_eq!(t.notice_text(), format!("close {in_front} first"));
        t.key(NamedKey::Escape);
        assert!(!t.app.term.settings_shown());
        assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
        assert_eq!(t.input(), "ls ", "{open:?}");
        assert_eq!(t.written(0), "", "{open:?}");
        assert_eq!(t.app.overlays.search.query, "", "{open:?}");
    }
}

/// During a search of the history the drop ends it as a paste does:
/// with the command stood on kept, and the path typed after it; with
/// nothing matched, the draft back, and the path after that, written
/// for the draft's line and not the search's (whose quote is open).
#[test]
fn a_drop_during_a_history_search_keeps_what_a_paste_keeps() {
    for (draft, search, kept) in [
        ("cat ", "zzz", "cat "),
        ("cat ", "\"zz", "cat "),
        ("", "git pul", "git pull"),
    ] {
        let Some(mut t) = TestApp::new() else { return };
        t.ran("git pull");
        t.ran("git push");
        t.type_text(draft);
        t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
        t.type_text(search);
        assert!(t.history_count().is_some(), "{search:?}: the search is on");
        t.drop_file(PHOTO);
        assert_eq!(t.input(), format!("{kept}{PHOTO_TYPED}"), "{search:?}");
        assert_eq!(t.history_count(), None, "{search:?}: the search is over");
    }
}

/// A drop of a name that cannot be typed changes nothing but the
/// notice: a search of the history stays on, the completion menu
/// stays up.
#[test]
fn a_refused_drop_leaves_the_search_and_the_menu_as_they_were() {
    let Some(mut t) = TestApp::new() else { return };
    t.ran("git pull");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("pul");
    t.drop_file("/tmp/a\nid");
    assert_eq!(t.notice_text(), "that file's name cannot be typed");
    assert!(t.history_count().is_some(), "the search is on");
    assert_eq!(t.input(), "git pull");

    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("drop-refused-menu");
    for name in ["alpha", "albatross"] {
        scratch.folder(name);
    }
    t.cd(0, scratch.dir());
    t.type_text("cat al");
    t.key(NamedKey::Tab);
    t.drop_file("/tmp/a\nid");
    assert_eq!(t.notice_text(), "that file's name cannot be typed");
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    assert_eq!(t.input(), "cat al");
}

/// With the completion menu up, a drop puts it away: Enter then runs
/// the line with the path in it, and does not take the menu's pick.
#[test]
fn a_drop_puts_the_completion_menu_away_and_enter_runs_the_line() {
    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("drop-menu");
    for name in ["alpha", "albatross"] {
        scratch.folder(name);
    }
    t.cd(0, scratch.dir());
    t.type_text("cat al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    t.drop_file(PHOTO);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), format!("cat al{PHOTO_TYPED}\r"));
}

/// While a name is typed a drop is refused, and a notice says to
/// finish the name first; the field is as it was, and the prompt and
/// the shell get nothing. Fails on a path typed into the field or the
/// box.
#[test]
fn a_drop_while_a_name_is_typed_is_refused_with_a_notice() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameTab);
    t.type_text("api");
    t.drop_file(PHOTO);
    assert_eq!(t.notice_text(), "finish the name first");
    assert_eq!(t.field(), ("api".into(), 3));
    assert_eq!((t.input(), t.written(0)), (String::new(), String::new()));
}
