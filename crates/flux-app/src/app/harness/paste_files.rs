//! Cmd+V with files, a picture or both on the clipboard: files are
//! typed as a drop of them is, text is pasted as before, and a
//! picture alone gets a notice that says which key pastes it. The
//! clipboard is a stand-in: no test reads the system's.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use flux_testlog::logged;
use log::Level;

use crate::app::desktop::{Board, Failed, Read};
use crate::keys::Action;

use super::file_drop::{NOTES, NOTES_TYPED, PHOTO, PHOTO_TYPED};
use super::test_app::{RUNNING, TestApp};

/// Stands in for the system clipboard, holding what a test puts on
/// it, and counting the times it is asked whether it holds a picture
/// (the system's reads the picture whole to say).
#[derive(Default)]
struct Loaded {
    files: Option<Vec<PathBuf>>,
    text: Option<String>,
    picture: bool,
    asked_for_picture: Arc<AtomicUsize>,
}

impl Board for Loaded {
    fn set_text(&mut self, text: String) -> bool {
        self.text = Some(text);
        true
    }

    fn text(&mut self) -> Read<String> {
        Ok(self.text.clone())
    }

    fn files(&mut self) -> Read<Vec<PathBuf>> {
        Ok(self.files.clone())
    }

    fn has_picture(&mut self) -> bool {
        self.asked_for_picture.fetch_add(1, Ordering::SeqCst);
        self.picture
    }
}

/// Stands in for a clipboard that fails: it takes nothing put on
/// it, and its read of one kind, `fails_at`, fails, said in the log
/// as the system's says it. It holds nothing of the other kinds. The
/// kinds it is asked for are noted in `asked`.
pub(super) struct Broken {
    fails_at: &'static str,
    asked: Arc<Mutex<Vec<&'static str>>>,
}

impl Broken {
    pub(super) fn failing_at(fails_at: &'static str) -> Self {
        Self {
            fails_at,
            asked: Arc::default(),
        }
    }

    fn read<T>(&self, what: &'static str) -> Read<T> {
        self.asked.lock().unwrap().push(what);
        if what == self.fails_at {
            log::warn!("Clipboard read of {what} failed: the board will not open");
            return Err(Failed);
        }
        Ok(None)
    }
}

impl Board for Broken {
    fn set_text(&mut self, _: String) -> bool {
        false
    }

    fn text(&mut self) -> Read<String> {
        self.read("text")
    }

    fn files(&mut self) -> Read<Vec<PathBuf>> {
        self.read("files")
    }

    fn has_picture(&mut self) -> bool {
        matches!(self.read::<()>("picture"), Ok(Some(())))
    }
}

impl TestApp {
    /// The clipboard holds what `board` holds; the times it is asked
    /// for a picture are counted in what is returned.
    fn holding(&mut self, board: Loaded) -> Arc<AtomicUsize> {
        let asked = board.asked_for_picture.clone();
        self.app.desktop.stand_in_clipboard(Box::new(board));
        asked
    }

    /// The clipboard holds `text`, and nothing else.
    pub(super) fn holding_text(&mut self, text: &str) {
        self.holding(Loaded {
            text: Some(text.into()),
            ..Loaded::default()
        });
    }
}

/// Cmd+V after `ls` is typed: the box still holds `ls`, and the
/// shell is sent nothing.
fn pastes_nothing(t: &mut TestApp) {
    t.type_text("ls");
    t.act(Action::Paste);
    assert_eq!(t.input(), "ls");
    assert_eq!(t.written(0), "");
}

/// Two files, as the Finder copies them.
fn both_files() -> Vec<PathBuf> {
    vec![PathBuf::from(PHOTO), PathBuf::from(NOTES)]
}

/// Files copied in the Finder, with their names as the text beside
/// them: the paths are pasted, typed as a drop of them is, in one
/// edit that one undo takes back. Nothing is asked of a picture.
#[test]
fn files_on_the_clipboard_are_pasted_as_paths_in_one_edit() {
    let Some(mut t) = TestApp::new() else { return };
    let asked = t.holding(Loaded {
        files: Some(both_files()),
        text: Some("my photo.png\nold notes.txt".into()),
        ..Loaded::default()
    });
    t.type_text("cat ");
    t.act(Action::Paste);
    assert_eq!(t.input(), format!("cat {PHOTO_TYPED}{NOTES_TYPED}"));
    assert_eq!(t.written(0), "");
    t.act(Action::Undo);
    assert_eq!(t.input(), "cat ");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

/// Of several files, one whose name cannot be typed is left out and
/// said; the others go in, in their order, as one edit.
#[test]
fn a_file_whose_name_cannot_be_typed_is_left_out_and_the_rest_go_in() {
    let Some(mut t) = TestApp::new() else { return };
    let mut files = both_files();
    files.insert(1, PathBuf::from("/tmp/a\nid"));
    t.holding(Loaded {
        files: Some(files),
        ..Loaded::default()
    });
    t.type_text("cat ");
    t.act(Action::Paste);
    assert_eq!(t.input(), format!("cat {PHOTO_TYPED}{NOTES_TYPED}"));
    assert_eq!(t.notice_text(), "that file's name cannot be typed");
    t.act(Action::Undo);
    assert_eq!(t.input(), "cat ");
}

/// Text pasted into the box has each `\r\n` and `\r` made `\n`, a
/// line break as Shift+Enter types it. A program gets the bytes as
/// they were.
#[test]
fn pasted_line_ends_are_made_one_in_the_box_and_left_for_a_program() {
    let text = "a\r\nb\rc\nd";
    let Some(mut t) = TestApp::new() else { return };
    t.holding(Loaded {
        text: Some(text.into()),
        ..Loaded::default()
    });
    t.act(Action::Paste);
    assert_eq!(t.input(), "a\nb\nc\nd");
    assert_eq!(t.written(0), "");

    t.app.term.input_mut().unwrap().clear();
    t.feed(0, RUNNING);
    assert_eq!(t.sent_by(|t| t.act(Action::Paste)), text);
    assert_eq!(t.input(), "");
}

/// To a running program that asked for bracketed paste, the files
/// are one paste, in its marks.
#[test]
fn files_go_to_a_program_as_one_paste() {
    let Some(mut t) = TestApp::new() else { return };
    t.holding(Loaded {
        files: Some(both_files()),
        ..Loaded::default()
    });
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?2004h");
    let sent = t.sent_by(|t| t.act(Action::Paste));
    assert_eq!(
        sent,
        format!("\x1b[200~{PHOTO_TYPED}{NOTES_TYPED}\x1b[201~")
    );
}

/// A picture with text, as a browser copies one: the text is pasted
/// as before, nothing is said, and the picture is not read.
#[test]
fn a_picture_with_text_pastes_the_text_and_says_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    let asked = t.holding(Loaded {
        text: Some("https://example.com/cat.png".into()),
        picture: true,
        ..Loaded::default()
    });
    t.act(Action::Paste);
    assert_eq!(t.input(), "https://example.com/cat.png");
    assert!(!t.notice());
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the picture was read");
}

/// A picture alone: nothing is pasted or sent, and a notice says
/// that Ctrl+V pastes it into a program that takes pictures.
#[test]
fn a_picture_alone_gets_a_notice_that_names_ctrl_v() {
    let Some(mut t) = TestApp::new() else { return };
    t.holding(Loaded {
        picture: true,
        ..Loaded::default()
    });
    pastes_nothing(&mut t);
    assert_eq!(
        t.notice_text(),
        "the clipboard holds a picture: Ctrl+V pastes it into a program that takes pictures"
    );
}

/// An empty clipboard, or one whose text is empty: nothing is pasted
/// and nothing is said.
#[test]
fn an_empty_clipboard_pastes_nothing_and_says_nothing() {
    for text in [None, Some(String::new())] {
        let Some(mut t) = TestApp::new() else { return };
        let asked = t.holding(Loaded {
            files: Some(Vec::new()),
            text,
            ..Loaded::default()
        });
        pastes_nothing(&mut t);
        assert!(!t.notice());
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }
}

/// A read that fails ends the press: the board is asked nothing more,
/// so its failure is said once, and nothing is pasted or shown. The
/// next press asks it again, from the start.
#[test]
fn a_failed_read_ends_the_press_and_is_said_once() {
    for (fails_at, asked) in [("files", vec!["files"]), ("text", vec!["files", "text"])] {
        let Some(mut t) = TestApp::new() else { return };
        let board = Broken::failing_at(fails_at);
        let noted = board.asked.clone();
        t.app.desktop.stand_in_clipboard(Box::new(board));
        let ((), log) = logged(|| pastes_nothing(&mut t));
        assert_eq!(*noted.lock().unwrap(), asked, "{fails_at}");
        assert_eq!(flux_testlog::at(&log, Level::Warn).len(), 1, "{fails_at}");
        assert!(!t.notice(), "{fails_at}");

        noted.lock().unwrap().clear();
        t.act(Action::Paste);
        assert_eq!(*noted.lock().unwrap(), asked, "{fails_at}: asked again");
    }
}

/// Files on the clipboard, and no text, paste nothing into a name
/// being typed, and nothing into the prompt behind it: the field
/// reads only text. Fails on paths pasted into the field, or a paste
/// that reaches the box.
#[test]
fn files_on_the_clipboard_paste_nothing_into_a_name() {
    let Some(mut t) = TestApp::new() else { return };
    t.holding(Loaded {
        files: Some(both_files()),
        ..Loaded::default()
    });
    t.rename(Action::RenameTab);
    t.act(Action::Paste);
    assert_eq!(t.field(), (String::new(), 0));
    assert_eq!((t.input(), t.written(0)), (String::new(), String::new()));
}
