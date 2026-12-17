//! The rest of a past command, offered dim after the cursor as a
//! command is typed: what the bar is handed, the keys that take it,
//! and the times it is not offered.

use std::sync::Arc;

use accesskit::ActivationHandler;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::config::FluxConfig;
use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::{PROMPT, TestApp};

impl TestApp {
    /// An app at a prompt whose history holds `commands`, oldest
    /// first.
    fn with_history(commands: &[&str]) -> Option<Self> {
        Self::with_history_and(commands, |_| {})
    }

    /// As [`Self::with_history`], with the shipped config changed by
    /// `change`.
    fn with_history_and(commands: &[&str], change: impl FnOnce(&mut FluxConfig)) -> Option<Self> {
        let mut t = Self::bare_with(change)?;
        t.app.new_tab();
        t.feed(0, PROMPT);
        for command in commands {
            t.app.typing.history.append((*command).to_string());
        }
        Some(t)
    }

    fn ctrl(&mut self, letter: &str) {
        self.chord(ModifiersState::CONTROL, Key::Character(letter.into()));
    }

    /// The focused input bar as last handed to the renderer: its
    /// text, and what it offers after the cursor.
    fn bar(&self) -> (String, Option<String>) {
        let bar = self.app.typing.input_bar.as_ref().expect("a focused bar");
        (bar.text.clone(), bar.suggestion.clone())
    }

    fn alt_right(&mut self) {
        self.chord(ModifiersState::ALT, Key::Named(NamedKey::ArrowRight));
    }
}

fn shown(text: &str, offered: &str) -> (String, Option<String>) {
    (text.into(), Some(offered.into()))
}

/// Typed text is offered the rest of the newest command that starts
/// with it. The bar's text is only what was typed. Right takes the
/// rest, and Enter runs the whole line.
#[test]
fn right_takes_what_is_offered_and_enter_runs_it_all() {
    let Some(mut t) = TestApp::with_history(&["git status --short", "ls"]) else {
        return;
    };
    t.type_text("g");
    assert_eq!(t.bar(), shown("g", "it status --short"));
    t.type_text("it st");
    assert_eq!(t.bar(), shown("git st", "atus --short"));
    assert_eq!((t.input(), t.cursor()), ("git st".into(), 6));
    t.key(NamedKey::ArrowRight);
    assert_eq!((t.input(), t.cursor()), ("git status --short".into(), 18));
    assert_eq!(t.bar(), ("git status --short".into(), None));
    t.key(NamedKey::Enter);
    let written = t.written(0);
    assert!(written.ends_with("git status --short\r"), "{written:?}");
}

/// End takes it too. Away from the end of the line nothing is
/// offered, and Right and End move as they always have.
#[test]
fn end_takes_it_and_mid_line_the_keys_move() {
    let Some(mut t) = TestApp::with_history(&["cargo test --release"]) else {
        return;
    };
    t.type_text("cargo t");
    t.key(NamedKey::ArrowLeft);
    t.key(NamedKey::ArrowLeft);
    assert_eq!(t.bar(), ("cargo t".into(), None));
    t.key(NamedKey::ArrowRight);
    assert_eq!((t.input(), t.cursor()), ("cargo t".into(), 6));
    t.key(NamedKey::End);
    assert_eq!((t.input(), t.cursor()), ("cargo t".into(), 7));
    assert_eq!(t.bar(), shown("cargo t", "est --release"));
    t.key(NamedKey::End);
    assert_eq!(t.input(), "cargo test --release");
}

/// Alt+Right takes the next word; with nothing offered it moves as
/// Right does. Shift+Right takes nothing.
#[test]
fn alt_right_takes_a_word_and_otherwise_moves() {
    let Some(mut t) = TestApp::with_history(&["git log --oneline -5"]) else {
        return;
    };
    t.type_text("git l");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::ArrowRight));
    assert_eq!(t.input(), "git l", "Shift+Right took it");
    t.alt_right();
    assert_eq!(t.input(), "git log");
    t.alt_right();
    assert_eq!(t.input(), "git log --oneline");
    assert_eq!(t.bar(), shown("git log --oneline", " -5"));
    t.key(NamedKey::Home);
    t.alt_right();
    assert_eq!((t.input(), t.cursor()), ("git log --oneline".into(), 1));
}

/// Undo after Right takes the whole rest back in one step, and it is
/// offered again.
#[test]
fn undo_takes_back_all_that_was_taken() {
    let Some(mut t) = TestApp::with_history(&["make docs && open target"]) else {
        return;
    };
    t.type_text("make d");
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.input(), "make docs && open target");
    t.act(Action::Undo);
    assert_eq!(t.input(), "make d");
    assert_eq!(t.bar(), shown("make d", "ocs && open target"));
}

/// A paste goes in as it is: the rest offered is not taken first,
/// only offered again for the longer line.
#[test]
fn a_paste_does_not_take_what_is_offered() {
    let Some(mut t) = TestApp::with_history(&["git status --short"]) else {
        return;
    };
    t.type_text("git st");
    t.app.desktop.set_clipboard_text("at".into());
    t.act(Action::Paste);
    assert_eq!(t.input(), "git stat");
    assert_eq!(t.bar(), shown("git stat", "us --short"));
}

/// The arrows walking the history: the line is a past command, and
/// nothing is offered for it though an older one goes on from it.
/// Right there takes nothing. Esc brings back the draft and what is
/// offered for it.
#[test]
fn nothing_is_offered_while_the_history_is_walked() {
    let Some(mut t) = TestApp::with_history(&["git status --short", "git status"]) else {
        return;
    };
    t.type_text("git st");
    assert_eq!(t.bar(), shown("git st", "atus"));
    t.key(NamedKey::ArrowUp);
    assert!(t.history_rows().is_some(), "the walk");
    assert_eq!(t.bar(), ("git status".into(), None));
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.input(), "git status");
    t.key(NamedKey::Escape);
    assert_eq!(t.bar(), shown("git st", "atus"));
}

/// A key that takes what is offered.
struct Taking {
    name: &'static str,
    press: fn(&mut TestApp),
    /// The line once it has taken from ` status --short` after `git`.
    taken: &'static str,
}

const TAKING_KEYS: [Taking; 3] = [
    Taking {
        name: "Right",
        press: |t| t.key(NamedKey::ArrowRight),
        taken: "git status --short",
    },
    Taking {
        name: "End",
        press: |t| t.key(NamedKey::End),
        taken: "git status --short",
    },
    Taking {
        name: "Alt+Right",
        press: TestApp::alt_right,
        taken: "git status",
    },
];

/// `git` typed, then a search of the history that matches nothing:
/// the box shows what was typed and the search words run together,
/// and nothing is offered.
fn a_failed_search(t: &mut TestApp) {
    t.type_text("git");
    assert_eq!(t.bar(), shown("git", " status --short"));
    t.ctrl("r");
    t.type_text("zzz");
    assert_eq!(t.bar(), ("gitzzz".into(), None), "the search matched");
}

/// A key that ends a search that matched nothing puts back what was
/// typed, and moves as it always has: what is offered for that line
/// was not on screen when the key came, so the key takes none of it.
/// Pressed again, now that it is shown, the key takes it.
#[test]
fn a_key_that_ends_a_failed_search_takes_nothing() {
    let Some(mut t) = TestApp::with_history(&["git status --short"]) else {
        return;
    };
    for Taking { name, press, taken } in TAKING_KEYS {
        a_failed_search(&mut t);
        press(&mut t);
        let unseen = "took what was not on screen";
        assert_eq!(
            (t.input(), t.cursor()),
            ("git".into(), 3),
            "{name} {unseen}"
        );
        assert_eq!(t.bar(), shown("git", " status --short"), "{name}");
        press(&mut t);
        assert_eq!(t.input(), taken, "{name} pressed again");
        t.ctrl("c");
    }
}

/// The same for a key bound to an action that does nothing here: a
/// move to the pane on the right, with one pane. The action ends the
/// search before it declines, and the key, handed on to the box,
/// takes nothing.
#[test]
fn a_bound_key_that_ends_a_failed_search_takes_nothing() {
    let rebind = |config: &mut FluxConfig| {
        let chord = "alt+right".to_string();
        config.keys.insert("focus_pane_right".into(), chord);
    };
    let Some(mut t) = TestApp::with_history_and(&["git status --short"], rebind) else {
        return;
    };
    a_failed_search(&mut t);
    t.alt_right();
    assert_eq!(
        t.bar(),
        shown("git", " status --short"),
        "Alt+Right took it"
    );
    t.alt_right();
    assert_eq!(t.input(), "git status", "pressed again");
}

/// A key that ends a search standing on a command leaves the command
/// in the box and acts on it: Left moves into it, and Right moves and
/// takes nothing that an older, longer command would offer.
#[test]
fn a_key_that_ends_a_search_on_a_command_only_moves() {
    let Some(mut t) = TestApp::with_history(&["git status --short", "git status"]) else {
        return;
    };
    t.type_text("git");
    t.ctrl("r");
    assert_eq!(t.input(), "git status", "the newest match");
    t.key(NamedKey::ArrowLeft);
    assert_eq!((t.input(), t.cursor()), ("git status".into(), 9));
    t.ctrl("r");
    assert_eq!((t.input(), t.cursor()), ("git status".into(), 10));
    t.key(NamedKey::ArrowRight);
    assert_eq!((t.input(), t.cursor()), ("git status".into(), 10));
    assert_eq!(t.bar(), ("git status".into(), None));
}

/// With Tab's menu up nothing is offered, and Right, which is not the
/// menu's key, moves the cursor and takes nothing, even at the end of
/// the line. Once the menu is gone it is offered again.
#[test]
fn nothing_is_offered_while_the_completion_menu_is_up() {
    let Some(mut t) = TestApp::with_history(&["cd alpha/src"]) else {
        return;
    };
    let scratch = Scratch::new("ghost-menu");
    scratch.folder("alpha");
    scratch.folder("albatross");
    let osc7 = format!("\x1b]7;file://localhost{}\x1b\\", scratch.dir().display());
    t.feed(0, osc7.as_bytes());
    t.type_text("cd al");
    assert_eq!(t.bar(), shown("cd al", "pha/src"));
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    assert_eq!(t.bar(), ("cd al".into(), None));
    t.key(NamedKey::ArrowLeft);
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.cursor(), 5, "Right moved the cursor");
    t.key(NamedKey::ArrowRight);
    assert_eq!((t.input(), t.cursor()), ("cd al".into(), 5));
    t.key(NamedKey::Escape);
    assert_eq!(t.bar(), shown("cd al", "pha/src"));
}

/// A dictation tool confirms what it typed by reading the input box:
/// the text it reads, and its caret, are what was typed, never what
/// is offered after it.
#[test]
fn an_accessibility_client_reads_only_what_was_typed() {
    let Some(mut t) = TestApp::with_history(&["git status --short"]) else {
        return;
    };
    t.stop_clock();
    let client = t.app.access.activation(Arc::new(|| {}));
    let mut client = client.expect("accessibility is on");
    assert!(client.request_initial_tree().is_some(), "the client asks");
    t.type_text("git st");
    assert_eq!(t.bar(), shown("git st", "atus --short"));
    let now = t.app.now();
    t.app.run_timers(now);
    assert_eq!(t.app.access.value().as_deref(), Some("git st"));
    assert_eq!(t.app.access.caret(), Some((0, 6)));
}
