//! The ways Flux ends besides Quit, and what the question does as
//! things change under it: the last shell going, the last tab
//! closed by hand, a command ending while the dialog is up, a
//! window too small for the dialog.

use winit::keyboard::NamedKey;

use crate::app::event_loop::Loop;
use crate::app::quit::QUIT_SETTLE;
use crate::keys::Action;
use crate::notices::CONFIRM_WINDOW;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

impl TestApp {
    /// The dialog is drawn, and the app is asking with it.
    fn dialog_up(&self) -> bool {
        let drawn = self.app.view.renderer.as_ref().unwrap().dialog();
        assert_eq!(drawn.is_some(), self.app.asking_to_quit());
        drawn.is_some()
    }

    fn dialog_title(&self) -> String {
        self.app.quit_question().unwrap().title.clone()
    }

    /// An app with one tab at a prompt and `confirm_quit` as given.
    fn confirming(when: &'static str) -> Option<Self> {
        let mut t = Self::bare_with(move |config| config.window.confirm_quit = when.into())?;
        t.app.new_tab();
        t.feed(0, PROMPT);
        Some(t)
    }

    /// The Quit key as a notice names it.
    fn quit_key(&self) -> String {
        let chord = self.app.prefs.keymap.chord_for(Action::Quit).unwrap();
        chord.to_label()
    }
}

/// The last shell ending by itself ends Flux in that same wake, with
/// no question: nothing is left. With the dialog up it is the same,
/// and the dialog comes down: the question is moot.
#[test]
fn the_last_shell_going_ends_flux_whether_or_not_it_was_asking() {
    let Some(mut t) = TestApp::new() else { return };
    t.shell(0)
        .pending
        .lock()
        .unwrap()
        .push(flux_terminal::pty::PtyEvent::Exited);
    assert_eq!(t.app.on_wake(), Loop::Exit, "in the wake that saw it go");

    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert!(t.dialog_up());
    t.exit(0);
    assert!(t.app.quitting, "nothing is left to ask about");
    assert!(!t.dialog_up(), "the dialog is taken down");
    assert_eq!(t.app.on_wake(), Loop::Exit);
}

/// One of two shells going with the dialog up ends nothing: the
/// question stands for the one still running.
#[test]
fn a_shell_going_while_another_runs_leaves_the_question_up() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::Quit);
    assert_eq!(t.dialog_title(), "2 commands are still running");
    t.exit(1);
    assert!(!t.app.quitting);
    assert!(t.dialog_up());
    assert_eq!(t.dialog_title(), "1 command is still running");
}

/// Closing the last tab by hand is quitting. At an idle prompt it
/// ends Flux in the same event, as it always has; under "always" it
/// asks, as Quit would.
#[test]
fn closing_the_last_tab_by_hand_asks_when_quit_would() {
    let Some(mut t) = TestApp::confirming("running") else {
        return;
    };
    t.act(Action::CloseTab);
    assert!(t.app.quitting, "idle: it ends");
    assert_eq!(t.app.on_wake(), Loop::Exit);

    let Some(mut t) = TestApp::confirming("always") else {
        return;
    };
    t.act(Action::ClosePane);
    assert!(!t.app.quitting, "always: closing the last shell asks");
    assert!(t.dialog_up());
    assert_eq!(t.dialog_title(), "Quit Flux?");
    assert_eq!(t.tabs(), 1, "the tab is still there");
    t.key(NamedKey::Escape);
    t.type_text("ls");
    assert_eq!(t.input(), "ls", "cancelled: back at the prompt");
    t.act(Action::CloseTab);
    t.key(NamedKey::Enter);
    assert!(t.app.quitting);

    // Not the last shell: no question, under "always" either.
    let Some(mut t) = TestApp::confirming("always") else {
        return;
    };
    t.act(Action::NewTab);
    t.act(Action::CloseTab);
    assert_eq!(t.tabs(), 1);
    assert!(!t.dialog_up() && !t.app.quitting);
}

/// The dialog follows what is running. A second command starting is
/// counted; one ending is taken off; and when the last one ends, the
/// dialog comes down with a word, and Flux does not quit by itself.
#[test]
fn the_dialog_follows_commands_as_they_start_and_end() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    t.feed(1, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert_eq!(t.dialog_title(), "1 command is still running");
    t.feed(1, RUNNING);
    assert_eq!(t.dialog_title(), "2 commands are still running");
    assert!(t.dialog_up(), "and it is drawn so");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(t.dialog_title(), "1 command is still running");
    t.feed(1, &finished(1));
    t.feed(1, PROMPT);
    assert!(!t.dialog_up(), "nothing runs: nothing to ask");
    assert!(!t.app.quitting, "but Flux does not quit by itself");
    assert_eq!(
        t.notice_text(),
        format!("nothing is running now — press {} to quit", t.quit_key())
    );
    t.act(Action::Quit);
    assert!(t.app.quitting);
}

/// Under "always" the question outlives the commands: it only stops
/// naming them.
#[test]
fn under_always_the_dialog_stays_when_the_last_command_ends() {
    let Some(mut t) = TestApp::confirming("always") else {
        return;
    };
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert_eq!(t.dialog_title(), "1 command is still running");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert!(t.dialog_up());
    assert_eq!(t.dialog_title(), "Quit Flux?");
}

/// A warning armed for closing a busy tab does not wait under the
/// dialog: after Esc, the close chord warns afresh and closes nothing.
#[test]
fn asking_to_quit_drops_an_armed_close_warning() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::CloseTab);
    assert!(t.notice(), "armed: press again to close");
    t.act(Action::Quit);
    assert!(!t.notice(), "the warning is gone under the dialog");
    t.key(NamedKey::Escape);
    t.act(Action::CloseTab);
    assert_eq!(t.tabs(), 2, "one press warns again; it does not close");
    assert!(t.notice());
}

/// In a window too small for the dialog and its buttons the question
/// is a notice, as closing a busy tab asks: not modal, answered by a
/// second Quit, and gone after its few seconds.
#[test]
fn a_window_too_small_for_the_dialog_asks_in_a_notice() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.feed(0, RUNNING);
    t.app.handle_resize(700, 150);
    t.act(Action::Quit);
    assert!(!t.app.quitting);
    assert!(!t.dialog_up(), "no room for a dialog");
    assert!(!t.overlay(), "a notice is not modal");
    let said = format!(
        "1 command is still running — press {} again to quit",
        t.quit_key()
    );
    assert_eq!(t.notice_text(), said);
    t.type_text("y");
    assert_eq!(t.written(0), "y", "keys still reach the program");

    // Left alone, it lapses: the next Quit asks afresh.
    t.app.clock_ahead += CONFIRM_WINDOW;
    let later = t.app.now();
    t.app.run_timers(later);
    assert!(!t.notice());
    t.act(Action::Quit);
    assert!(!t.app.quitting);
    assert_eq!(t.notice_text(), said);

    t.app.clock_ahead += QUIT_SETTLE;
    t.act(Action::Quit);
    assert!(t.app.quitting, "pressed again while it asks");
}

/// A dialog on screen when the window shrinks under it becomes the
/// notice; it does not stay as buttons no click can reach.
#[test]
fn a_window_shrunk_under_the_dialog_turns_it_into_a_notice() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert!(t.dialog_up());
    t.app.handle_resize(700, 150);
    assert!(!t.dialog_up());
    assert!(
        t.notice_text()
            .starts_with("1 command is still running — press ")
    );
    assert!(!t.app.quitting);
}
