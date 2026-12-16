//! Command history: walking back, Ctrl-R search, and one history for
//! all panes.

use flux_types::num;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::scratch::Scratch;
use super::shared::split_app;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// Up at the prompt opens the history panel above the input bar:
/// the commands run before, the one stood on lit. It follows the
/// arrows, and goes when a command is taken or the walk is left.
#[test]
fn walking_back_through_history_shows_it_as_a_list() {
    let Some(mut t) = TestApp::new() else { return };
    let rows = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().history_rows();
    for command in ["git pull", "cargo build", "ls -la"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    assert_eq!(rows(&t), None, "not while a new command is typed");
    t.type_text("dra");
    assert_eq!(rows(&t), None);

    t.key(NamedKey::ArrowUp);
    let (top, tall, count) = rows(&t).expect("the panel");
    assert_eq!(count, 3);
    assert_eq!(t.input(), "ls -la");
    // It stands on the input bar, above it.
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let bottom = top + tall * (num::f32_from_usize(count) + 2.0);
    assert!(bottom <= pane.y + pane.height && bottom > pane.y + pane.height * 0.5);

    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git pull");
    assert!(rows(&t).is_some());
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "cargo build");

    // Esc leaves the walk: the draft is back and the panel gone.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "dra");
    assert_eq!(rows(&t), None);

    // Enter on a recalled command runs it, and the panel goes.
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::Enter);
    assert!(t.written(0).ends_with("ls -la\r") || t.written(0).ends_with("ls -la\n"));
    assert_eq!(rows(&t), None);
}

/// Ctrl+R searches the history: the panel shows the commands that
/// hold what is typed, the arrows move through them, Enter runs the
/// one stood on, and Esc puts back what was being typed.
#[test]
fn ctrl_r_searches_the_history() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build", "git push", "ls -la"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    let sent = t.written(0).len();
    t.type_text("dra");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert_eq!(t.history_count(), Some(0), "nothing holds `dra`");
    assert_eq!(t.written(0).len(), sent, "Ctrl+R was sent to the shell");

    the_search_narrows_as_typed_and_the_arrows_walk_it(&mut t);
    shift_and_half_an_accent_do_not_end_the_search(&mut t);

    // Esc: the draft is back, the panel gone.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "dra");
    assert_eq!(t.history_count(), None);

    enter_on_a_search_that_matches_nothing_runs_nothing(&mut t, sent);
    enter_runs_the_command_the_search_stands_on(&mut t, sent);
}

/// With the draft rubbed out the panel shows everything; typing
/// narrows it to what holds the words, newest first, and the arrows
/// and a second Ctrl+R move through those.
fn the_search_narrows_as_typed_and_the_arrows_walk_it(t: &mut TestApp) {
    for _ in 0..3 {
        t.key(NamedKey::Backspace);
    }
    assert_eq!(t.history_count(), Some(4), "everything");
    t.type_text("git p");
    assert_eq!(t.history_count(), Some(2));
    assert_eq!(t.input(), "git push", "the newest match");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git pull");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "git push");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert_eq!(t.input(), "git pull", "Ctrl+R again is the one before");
    assert_eq!(t.history_count(), Some(2), "and the search goes on");
}

/// A capital letter: Shift goes down first, and is not a key that
/// ends the search. The first half of an accent is not one either.
fn shift_and_half_an_accent_do_not_end_the_search(t: &mut TestApp) {
    t.chord(ModifiersState::SHIFT, Key::Character("u".into()));
    assert_eq!(
        t.app.term.input_ref().unwrap().search_query(),
        Some("git pU")
    );
    assert_eq!(t.history_count(), Some(2), "any case matches");
    t.key(NamedKey::Backspace);
    // The first half of an accent is not one either.
    t.press(Key::Dead(Some('´')), None);
    assert_eq!(t.history_count(), Some(2));
}

/// Enter on a search that matches nothing runs nothing: the box
/// showed the draft and the search words run together, which is no
/// command anyone asked for. The search ends, the draft is back, and
/// a second Enter is an ordinary one. `sent` is how much the shell
/// had been sent before the search.
fn enter_on_a_search_that_matches_nothing_runs_nothing(t: &mut TestApp, sent: usize) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("x");
    assert_eq!(t.input(), "drax");
    assert_eq!(t.history_count(), Some(0));
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0).len(), sent, "something was run");
    assert_eq!(t.input(), "dra");
    assert_eq!(t.history_count(), None);
}

/// Enter runs the command stood on.
fn enter_runs_the_command_the_search_stands_on(t: &mut TestApp, sent: usize) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    for _ in 0..3 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("cargo");
    t.key(NamedKey::Enter);
    assert!(
        t.written(0).get(sent..).unwrap().starts_with("cargo build"),
        "{:?}",
        t.written(0).get(sent..).unwrap()
    );
    assert_eq!(t.history_count(), None);
}

/// Ctrl+C, an edit, and an action each end a walk or a search, and
/// the panel goes with it.
#[test]
fn leaving_a_recall_takes_the_history_panel_down() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build"] {
        t.app.typing.history.append(command.into());
    }
    ctrl_c_abandons_a_walk_and_esc_brings_nothing_back(&mut t);
    ctrl_c_ends_a_search(&mut t);
    typing_onto_a_recalled_command_makes_it_a_new_one(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    an_action_ends_a_search_before_it_acts(&mut t);
}

/// Ctrl+C: the line is abandoned, and Esc brings nothing back.
fn ctrl_c_abandons_a_walk_and_esc_brings_nothing_back(t: &mut TestApp) {
    t.type_text("draft");
    t.key(NamedKey::ArrowUp);
    assert!(t.history_rows().is_some());
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.history_rows(), None);
    let sent = t.written(0);
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "", "no old draft");
    assert_eq!(t.written(0), format!("{sent}\x1b"), "nothing to dismiss");
}

/// Ctrl+C in a search.
fn ctrl_c_ends_a_search(t: &mut TestApp) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert!(t.history_rows().is_some());
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.history_rows(), None);
}

/// Typing onto a recalled command makes it a new one.
fn typing_onto_a_recalled_command_makes_it_a_new_one(t: &mut TestApp) {
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo build");
    t.type_text(" --release");
    assert_eq!(t.input(), "cargo build --release");
    assert_eq!(t.history_rows(), None);
}

/// An action (here Undo) ends a search first; it does not act
/// behind it.
fn an_action_ends_a_search_before_it_acts(t: &mut TestApp) {
    t.type_text("dra");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.key(NamedKey::Backspace);
    t.key(NamedKey::Backspace);
    t.key(NamedKey::Backspace);
    assert_eq!(t.input(), "cargo build");
    t.act(Action::Undo);
    assert_eq!(t.app.term.input_ref().unwrap().search_query(), None);
    assert_eq!(t.input(), "dra", "the search was undone");
    assert_eq!(t.history_rows(), None);
}

/// Every pane has the one history: a command run in one pane is
/// there in the others at once, and in panes opened later.
#[test]
fn panes_share_one_history() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.type_text("cargo test");
    t.key(NamedKey::Enter);
    t.feed(1, RUNNING);
    t.feed(1, &finished(0));
    t.feed(1, PROMPT);

    assert!(t.app.focus_pane_direction(-1, 0), "to the left pane");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo test");
    t.key(NamedKey::Escape);
    t.type_text("git push");
    t.key(NamedKey::Enter);

    t.app.new_tab();
    t.feed(2, PROMPT);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git push");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo test");
}

/// What another terminal has run since Flux started is there when
/// a walk back begins: the shell's history file is read again once
/// it has changed.
#[test]
fn commands_from_other_terminals_are_in_the_history() {
    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("shell-history");
    let file = scratch.dir().join("zsh_history");
    std::fs::write(&file, ": 100:0;ls\n").unwrap();
    let mut shell = flux_shell::history::HistoryFile::new(file.clone(), flux_shell::history::zsh);
    assert_eq!(
        t.app
            .typing
            .history
            .take_in(shell.read_if_changed().unwrap()),
        1
    );
    t.app.typing.shell_history = Some(shell);

    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls");
    // Mid-walk the file is left alone: the list does not move under
    // the arrows.
    std::fs::write(&file, ": 100:0;ls\n: 200:0;vim notes.md\n").unwrap();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "", "nothing newer appeared mid-walk");

    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "vim notes.md", "run in another terminal");
    t.key(NamedKey::Escape);

    std::fs::write(
        &file,
        ": 100:0;ls\n: 200:0;vim notes.md\n: 300:0;make docs\n",
    )
    .unwrap();
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("make");
    assert_eq!(t.input(), "make docs", "a search reads it too");
}
