//! Quitting asks first while something is running: by key, by the
//! menu bar, by the window's close button; and the dialog is modal.

use flux_renderer::DialogHit;
use winit::keyboard::NamedKey;

use crate::app::quit::QUIT_SETTLE;
use crate::keys::Action;

use super::scratch::{Scratch, shipped_config_with};
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

impl TestApp {
    /// True when the question is up. Also checks that what is drawn
    /// is what the app is asking.
    fn asking(&self) -> bool {
        let drawn = self.app.view.renderer.as_ref().unwrap().dialog();
        assert_eq!(drawn, self.app.quit_question());
        assert_eq!(drawn.is_some(), self.app.asking_to_quit());
        drawn.is_some()
    }

    /// Let the moment pass in which "quit" is not taken as an answer.
    fn past_the_settle(&mut self) {
        self.app.clock_ahead += QUIT_SETTLE;
    }

    /// The middle of one of the dialog's buttons.
    fn dialog_button(&self, which: DialogHit) -> (f64, f64) {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let (x, y) = renderer
            .dialog_button_center(which)
            .unwrap_or_else(|| panic!("the dialog has no {which:?} button"));
        (f64::from(x), f64::from(y))
    }

    /// An app with a command running in its one pane.
    fn busy() -> Option<Self> {
        let mut t = Self::new()?;
        t.feed(0, RUNNING);
        Some(t)
    }
}

#[test]
fn quit_at_an_idle_prompt_quits_at_once() {
    let Some(mut t) = TestApp::new() else { return };
    assert!(!t.app.quitting);
    t.act(Action::Quit);
    assert!(t.app.quitting, "nothing was running: no question");
    assert!(!t.asking());
}

#[test]
fn quit_with_a_command_running_asks_and_does_not_quit() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    assert!(!t.app.quitting, "a command is running");
    assert!(t.asking());
    assert!(t.overlay(), "the question is modal");
    let dialog = t.app.quit_question().unwrap();
    assert_eq!(dialog.title, "1 command is still running");
    assert_eq!(dialog.lines.len(), 1);
    assert_eq!(
        (dialog.confirm.as_str(), dialog.cancel.as_str()),
        ("Quit anyway", "Cancel")
    );
}

#[test]
fn a_command_that_finished_is_not_asked_about() {
    let Some(mut t) = TestApp::busy() else { return };
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.act(Action::Quit);
    assert!(t.app.quitting);
}

#[test]
fn enter_answers_quit() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    t.past_the_settle();
    t.key(NamedKey::Enter);
    assert!(t.app.quitting);
    assert_eq!(t.written(0), "", "the Enter was the dialog's");
}

#[test]
fn a_second_quit_answers_quit() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    t.past_the_settle();
    t.act(Action::Quit);
    assert!(t.app.quitting);
}

/// A held Cmd+Q repeats. The repeats must not answer the question
/// the first press raised, however long the key is held; nor may an
/// Enter that was already on its way down.
#[test]
fn a_held_quit_key_does_not_answer_its_own_question() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    t.key(NamedKey::Enter);
    assert!(!t.app.quitting, "Enter in the same moment is not an answer");
    for _ in 0..40 {
        t.app.clock_ahead += QUIT_SETTLE / 4;
        t.act(Action::Quit);
    }
    assert!(!t.app.quitting, "ten settles of repeats, none an answer");
    assert!(t.asking());
    t.past_the_settle();
    t.act(Action::Quit);
    assert!(t.app.quitting, "let go, then pressed again");
}

#[test]
fn escape_cancels_and_keys_reach_the_shell_again() {
    let Some(mut t) = TestApp::busy() else { return };
    t.type_text("a");
    assert_eq!(t.written(0), "a", "a running command gets the keys");

    t.act(Action::Quit);
    t.type_text("rm -rf");
    t.key(NamedKey::Tab);
    t.act(Action::NewTab);
    t.act(Action::CommandPalette);
    assert_eq!(t.written(0), "a", "nothing typed reached the shell");
    assert_eq!(t.tabs(), 1, "no shortcut ran behind the question");
    assert!(t.asking(), "still up");

    t.key(NamedKey::Escape);
    assert!(!t.asking());
    assert!(!t.overlay());
    assert!(!t.app.quitting);
    assert_eq!(t.written(0), "a", "the Esc was the dialog's");
    t.type_text("b");
    assert_eq!(t.written(0), "ab");
}

#[test]
fn the_close_button_takes_the_same_path() {
    // What `window_event` does with a close request. (The event
    // itself cannot be made without a running event loop.)
    let source = include_str!("../event_loop.rs");
    assert!(source.contains("WindowEvent::CloseRequested => self.request_quit(),"));

    let Some(mut t) = TestApp::new() else { return };
    t.app.request_quit();
    assert!(t.app.quitting, "idle: the window closes");

    let Some(mut t) = TestApp::busy() else { return };
    t.app.request_quit();
    assert!(!t.app.quitting);
    assert!(t.asking());
    // A double-click on the button is not a question and its answer.
    t.app.request_quit();
    assert!(!t.app.quitting);
    t.past_the_settle();
    t.app.request_quit();
    assert!(t.app.quitting);
}

#[test]
fn never_quits_at_once_and_always_asks_at_an_idle_prompt() {
    let set = |when: &'static str| {
        TestApp::bare_with(move |config| config.window.confirm_quit = when.into()).map(|mut t| {
            t.app.new_tab();
            t.feed(0, PROMPT);
            t
        })
    };
    let Some(mut t) = set("never") else { return };
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert!(t.app.quitting, "never: no question, whatever runs");
    assert!(!t.asking());

    let Some(mut t) = set("always") else { return };
    t.act(Action::Quit);
    assert!(!t.app.quitting, "always: asked at an idle prompt");
    assert!(t.asking());
    let dialog = t.app.quit_question().unwrap();
    assert_eq!(dialog.title, "Quit Flux?");
    assert!(dialog.lines.is_empty());
    assert_eq!(dialog.confirm, "Quit");
    t.type_text("ls");
    assert_eq!(t.input(), "", "nothing typed into the input box");
    t.key(NamedKey::Escape);
    t.type_text("ls");
    assert_eq!(t.input(), "ls");
}

#[test]
fn the_buttons_answer_and_a_click_elsewhere_does_nothing() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    t.past_the_settle();
    // Off the box, on the pane behind: not an answer, and not a
    // click on the pane.
    t.click(20.0, 990.0);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(t.asking());
    assert!(!t.app.quitting);

    let (x, y) = t.dialog_button(DialogHit::Cancel);
    t.click(x, y);
    assert!(!t.asking());
    assert!(!t.app.quitting);

    t.act(Action::Quit);
    t.past_the_settle();
    let (x, y) = t.dialog_button(DialogHit::Confirm);
    t.click(x, y);
    assert!(t.app.quitting);
}

#[test]
fn quit_runs_from_under_an_overlay_and_from_the_menu_bar() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::CommandPalette);
    t.act(Action::Quit);
    assert!(t.asking(), "the palette gave way to the question");
    assert!(matches!(
        t.app.overlays.popup,
        crate::app::PopupState::Hidden
    ));
    t.key(NamedKey::Escape);

    // The menu item, as macOS delivers Cmd+Q.
    t.app.menu.last_key_action = None;
    t.app.run_menu_action(Action::Quit, t.app.now());
    assert!(t.asking());
    assert!(!t.app.quitting);
    t.past_the_settle();
    t.app.menu.last_menu_action = None;
    t.app.run_menu_action(Action::Quit, t.app.now());
    assert!(t.app.quitting);

    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ShowShortcuts);
    t.act(Action::Quit);
    assert!(t.app.quitting, "idle: quits from under the sheet");
}

#[test]
fn every_busy_pane_in_every_tab_is_counted_and_the_first_few_named() {
    let Some(mut t) = TestApp::busy() else { return };
    *t.shell(0).in_front.lock().unwrap() = Some("claude".into());
    for shell in 1..6 {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
        t.feed(shell, RUNNING);
    }
    // One more, idle, and a full-screen program in a split.
    t.act(Action::SplitRight);
    t.feed(6, PROMPT);
    assert_eq!(t.app.running_commands().len(), 6);
    t.feed(6, b"\x1b[?1049h");
    let running = t.app.running_commands();
    assert_eq!(running.len(), 7, "a full-screen program counts");
    assert!(running[0].starts_with("claude — "), "{running:?}");
    assert!(running[1].starts_with("a command — "), "{running:?}");

    t.act(Action::Quit);
    let dialog = t.app.quit_question().unwrap();
    assert_eq!(dialog.title, "7 commands are still running");
    assert_eq!(dialog.lines.len(), 5, "four named and a count");
    assert_eq!(dialog.lines[0], running[0]);
    assert_eq!(dialog.lines[4], "and 3 more");
}

/// A shell that does not mark its commands cannot say one is
/// running. The system can say a program is in front of it.
#[test]
fn a_shell_with_no_integration_is_busy_when_a_program_is_in_front() {
    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    t.act(Action::Quit);
    assert!(t.app.quitting, "a bare shell at its prompt is idle");

    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    *t.shell(0).in_front.lock().unwrap() = Some("vim".into());
    t.act(Action::Quit);
    assert!(!t.app.quitting);
    assert_eq!(t.app.quit_question().unwrap().lines.len(), 1);
    assert!(t.app.quit_question().unwrap().lines[0].starts_with("vim — "));
    t.key(NamedKey::Escape);
    // Closing its tab asks by the same rule.
    t.act(Action::CloseTab);
    assert_eq!(t.tabs(), 1, "the first press only asks");
    assert!(t.notice());
}

#[test]
fn the_question_is_drawn_again_when_the_window_changes_size() {
    let Some(mut t) = TestApp::busy() else { return };
    t.act(Action::Quit);
    let before = t.dialog_button(DialogHit::Confirm);
    t.app.handle_resize(1200, 800);
    assert!(t.asking());
    let after = t.dialog_button(DialogHit::Confirm);
    assert_ne!(before, after, "the box is in the middle of the new window");
    assert_eq!(
        t.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .dialog_hit(num_f32(after.0), num_f32(after.1)),
        DialogHit::Confirm
    );
}

fn num_f32(value: f64) -> f32 {
    flux_types::num::f32_from_f64(value)
}

/// `[window] confirm_quit` is read each time Flux is asked to quit:
/// a save of the config changes the answer in the running window.
#[test]
fn the_setting_is_taken_from_a_saved_config_at_once() {
    let scratch = Scratch::new("quit-live");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.feed(0, RUNNING);
    let never = shipped_config_with("confirm_quit = \"running\"", "confirm_quit = \"never\"");
    std::fs::write(scratch.dir().join("config.toml"), never).unwrap();
    t.look();
    assert_eq!(t.app.prefs.config.window.confirm_quit, "never");
    t.act(Action::Quit);
    assert!(t.app.quitting, "never, as of the save");
}
