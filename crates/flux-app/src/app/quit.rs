//! Quitting: what is still running, the question asked before a
//! quit that would end it, and the answers.
//!
//! Every way of asking Flux to quit that Flux sees ends in
//! [`App::request_quit`]: the Quit action, by its key, the menu bar,
//! the palette or the window's close button, which runs it. With
//! nothing to ask about it quits at once. Otherwise a dialog names
//! what is running, and until it is answered every key and click is
//! the dialog's.
//!
//! What Flux does not see is not asked about: a signal, and the
//! system ending the app at logout or shutdown.

use std::time::{Duration, Instant};

use flux_renderer::{Dialog, DialogHit, NoticeTone};
use flux_types::num;
use flux_types::{DialogStrip, Key, NamedKey};

use super::sidebar::tab_name;
use super::{App, KeyInput};
use crate::keys::Action;
use crate::mux::Pane;
use crate::notices::{CONFIRM_WINDOW, Target, live};
use flux_config::ConfirmQuit;

/// The most running commands the question names; the rest are
/// counted in one more line.
const NAMED: usize = 4;

/// How long after the Quit that raised the question another Quit is
/// not taken as its answer. A held Cmd+Q repeats, and the repeats
/// must not answer the question the first press raised. Longer than
/// the wait before a held key repeats, and than a double-click.
/// Enter and the button are answers at any moment.
pub(crate) const QUIT_SETTLE: Duration = Duration::from_millis(600);

/// A Quit this soon after the last one is the same key still held,
/// not a second press. The menu bar delivers a held Cmd+Q as one
/// Quit after another with nothing to tell them from presses but how
/// close together they come: about 90 ms as macOS ships.
pub(crate) const QUIT_REPEAT: Duration = Duration::from_millis(150);

/// What the question is filed under among the notices, when it is
/// asked as a notice.
const QUIT_QUESTION: Target = ("quit", 0);

/// The question being asked, and when quitting was asked for.
pub(crate) struct QuitAsk {
    dialog: Dialog,
    /// When the Quit that raised the question came.
    opened: Instant,
    /// When Quit last came, that one or a later one.
    last: Instant,
    /// Asked as a notice ("press again to quit"), in a window too
    /// small for the dialog. Not modal, and it lapses with the notice.
    as_notice: bool,
}

impl QuitAsk {
    /// Asked as a dialog, which takes every key and click.
    pub(crate) const fn is_dialog(&self) -> bool {
        !self.as_notice
    }
}

/// Whether something is running in `pane` that closing it would end:
/// a command the shell has started and not finished, or a
/// full-screen program. A shell that does not say when its commands
/// start and end is asked of the system: anything but the shell in
/// front counts. An idle prompt does not.
///
/// Considered and left so:
/// - A job in the background (`sleep 100 &`) is not counted. The
///   shell is at its prompt, and that is all Flux is told.
/// - An idle prompt inside `ssh`, `tmux` or `sudo -s` is counted:
///   to the shell that started it, that program is still running,
///   and Flux cannot see what goes on inside it.
pub(super) fn is_busy(pane: &Pane) -> bool {
    let terminal = &pane.terminal;
    terminal.is_executing()
        || terminal.is_alt_screen()
        || (!terminal.integration_active() && pane.foreground_process_name().is_some())
}

/// What is running in `pane`, in a word: the program in front, or
/// the first word of the command line, or failing both "a command".
fn running_name(pane: &Pane) -> String {
    let typed = || {
        let command = pane.terminal.last_command()?;
        let word = command.text.split_whitespace().next()?;
        Some(word.to_string())
    };
    pane.foreground_process_name()
        .or_else(typed)
        .unwrap_or_else(|| "a command".to_string())
}

/// The dialog that asks before quitting with `running` (a line for
/// each busy pane) still going.
fn question(running: &[String]) -> Dialog {
    let title = match running.len() {
        0 => "Quit Flux?".to_string(),
        1 => "1 command is still running".to_string(),
        n => format!("{n} commands are still running"),
    };
    let mut lines: Vec<String> = running.iter().take(NAMED).cloned().collect();
    if running.len() > NAMED {
        lines.push(format!("and {} more", running.len() - NAMED));
    }
    Dialog {
        title,
        lines,
        confirm: if running.is_empty() {
            "Quit".into()
        } else {
            "Quit anyway".into()
        },
        cancel: "Cancel".into(),
        hint: "Enter quits · Esc cancels".into(),
    }
}

impl App {
    /// Every pane with something running in it, as a line for the
    /// question: what runs, and the tab it is in.
    pub(crate) fn running_commands(&self) -> Vec<String> {
        let mut running = Vec::new();
        for tab in &self.term.mux.tabs {
            let name = tab_name(tab);
            for pane in tab.root.panes() {
                if is_busy(pane) {
                    running.push(format!("{} — {name}", running_name(pane)));
                }
            }
        }
        running
    }

    /// Whether the dialog is on screen, taking every key and click.
    pub(crate) fn asking_to_quit(&self) -> bool {
        self.overlays
            .quit_ask
            .as_ref()
            .is_some_and(QuitAsk::is_dialog)
    }

    /// Flux was asked to quit: by the Quit action or the window's
    /// close button. Quits at once when `[window] confirm_quit` does
    /// not call for a question; otherwise asks. Asked again while
    /// the question stands, it takes that as "quit", unless it is
    /// the same press still held (see [`QUIT_SETTLE`]).
    pub(crate) fn request_quit(&mut self) {
        let now = self.now();
        self.forget_a_lapsed_question(now);
        if let Some(ask) = &mut self.overlays.quit_ask {
            let since = |at| now.saturating_duration_since(at);
            let held = since(ask.opened) < QUIT_SETTLE || since(ask.last) < QUIT_REPEAT;
            ask.last = now;
            if !held {
                self.end_app("quit asked for twice");
            }
            return;
        }
        let running = self.running_commands();
        let ask = match self.prefs.config.window.confirm_quit() {
            ConfirmQuit::Never => false,
            ConfirmQuit::Always => true,
            ConfirmQuit::Running => !running.is_empty(),
        };
        if !ask {
            return self.end_app("quit asked for");
        }
        // Nothing else stays open, or armed, under the question.
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.notices.drop_question();
        self.overlays.quit_ask = Some(QuitAsk {
            dialog: question(&running),
            opened: now,
            last: now,
            as_notice: false,
        });
        self.aim_rail();
        self.bring_window_forward();
        self.refresh_notice();
        self.refresh_quit_dialog();
    }

    /// A question asked as a notice is gone when its notice is: after
    /// its few seconds, or when something else took the notice's place.
    fn forget_a_lapsed_question(&mut self, now: Instant) {
        let lapsed = self.overlays.quit_ask.as_ref().is_some_and(|ask| {
            ask.as_notice
                && (!live(ask.opened, CONFIRM_WINDOW, now)
                    || self.notices.asked_about() != Some(QUIT_QUESTION))
        });
        if lapsed {
            self.overlays.quit_ask = None;
        }
    }

    /// The window comes to the front, out of the Dock if it is
    /// there: the question must be seen, and a file dropped on it
    /// brings it forward as a click would.
    pub(super) fn bring_window_forward(&self) {
        if let Some(window) = &self.view.window {
            window.set_minimized(false);
            window.focus_window();
        }
    }

    /// The one place that ends Flux. The event loop ends after the
    /// event in hand, and saves the session on its way out. A
    /// question still up is moot and comes down.
    fn end_app(&mut self, why: &str) {
        log::info!("{why}: closing the window");
        self.quitting = true;
        self.take_question_down();
        self.view.request_redraw();
    }

    /// No shell is left in any tab: the last one ended by itself, or
    /// its tab was closed. There is nothing left to run or to ask
    /// about, so Flux ends, whether or not a question was up.
    pub(super) fn last_shell_gone(&mut self) {
        self.end_app("the last shell is gone");
    }

    /// Whether closing tab `index` by hand should ask as Quit does:
    /// it holds the last shell, nothing is running in it (a running
    /// command has the tab's own warning), and `confirm_quit` is
    /// "always". Closing the last shell is quitting.
    pub(super) fn closing_asks_as_quit(&self, index: usize) -> bool {
        let tabs = &self.term.mux.tabs;
        let shells = tabs.iter().filter(|tab| tab.page().is_none()).count();
        let this_is_the_last = shells == 1
            && tabs.get(index).is_some_and(|tab| {
                tab.page().is_none() && !tab.root.panes().into_iter().any(is_busy)
            });
        this_is_the_last && self.prefs.config.window.confirm_quit() == ConfirmQuit::Always
    }

    /// "Quit anyway", by Enter or the button: an answer at any moment.
    fn answer_quit(&mut self) {
        self.end_app("quit confirmed");
    }

    /// "Cancel": take the question down and carry on.
    fn cancel_quit(&mut self) {
        self.take_question_down();
        // The pointer may be on the sidebar.
        self.hover_under_pointer();
        self.aim_rail();
        self.view.request_redraw();
    }

    /// Stop asking, however it was asked.
    fn take_question_down(&mut self) {
        let Some(ask) = self.overlays.quit_ask.take() else {
            return;
        };
        if ask.as_notice {
            if self.notices.asked_about() == Some(QUIT_QUESTION) {
                self.notices.drop_question();
            }
            self.refresh_notice();
        } else if let Some(renderer) = &mut self.view.renderer {
            renderer.set_dialog(None);
        }
        self.dialog_drawn = None;
    }

    /// Draw the dialog as it stands, or nothing with none. Also
    /// called after a resize and a change of theme, with the
    /// overlays. In a window too small for the dialog and its
    /// buttons, the question becomes a notice.
    pub(super) fn refresh_quit_dialog(&mut self) {
        let Some(ask) = &self.overlays.quit_ask else {
            return;
        };
        if ask.as_notice {
            self.dialog_drawn = None;
            return;
        }
        let dialog = ask.dialog.clone();
        let Some(fits) = self
            .view
            .renderer
            .as_mut()
            .map(|renderer| renderer.set_dialog(Some(&dialog)))
        else {
            return;
        };
        if fits {
            self.dialog_drawn = Some(DialogStrip {
                dialog,
                hover: None,
            });
            self.point_at_quit_dialog();
        } else {
            self.dialog_drawn = None;
            self.ask_in_a_notice(&dialog.title);
        }
        self.view.request_redraw();
    }

    /// Ask in the notice line, the way closing a busy tab asks: the
    /// window has no room for the dialog. Not modal; a second Quit
    /// while the notice is up is the answer.
    fn ask_in_a_notice(&mut self, title: &str) {
        let now = self.now();
        let text = format!("{title} — {} again to quit", self.quit_key());
        if let Some(ask) = &mut self.overlays.quit_ask {
            ask.as_notice = true;
            // The notice's few seconds start now.
            ask.opened = now;
            ask.last = now;
        }
        self.notices.ask(QUIT_QUESTION, text, now);
        self.refresh_notice();
        // No longer modal: the pointer may be on the sidebar.
        self.hover_under_pointer();
        self.aim_rail();
    }

    /// How to ask for Quit: its key as people read it, or failing a
    /// key, its name.
    fn quit_key(&self) -> String {
        match quit_action().and_then(|quit| self.prefs.keymap.chord_for(quit)) {
            Some(chord) => format!("press {}", chord.to_label()),
            None => "pick Quit".to_string(),
        }
    }

    /// The window's close button: the Quit action, by the road its key
    /// and its menu row take (`run_action`), so a name being typed is
    /// dropped first; then Flux quits or asks.
    pub(crate) fn close_button(&mut self) {
        let Some(quit) = quit_action() else {
            log::error!("no action quits: the close button asks as Quit does");
            return self.request_quit();
        };
        self.run_action(quit);
    }

    /// A command may have started or ended (shells have had their
    /// say): bring the question up to date. When it was asked only
    /// because something was running and nothing is now, it comes
    /// down and a notice says so. Flux does not quit by itself.
    pub(super) fn recount_quit_question(&mut self) {
        if self.quitting {
            return;
        }
        let Some(ask) = &self.overlays.quit_ask else {
            return;
        };
        let running = self.running_commands();
        let wanted = question(&running);
        if wanted == ask.dialog {
            return;
        }
        let only_while_running = self.prefs.config.window.confirm_quit() == ConfirmQuit::Running;
        if running.is_empty() && only_while_running {
            self.cancel_quit();
            let text = format!("nothing is running now — {} to quit", self.quit_key());
            return self.flash_notice(text, NoticeTone::Info);
        }
        if let Some(ask) = &mut self.overlays.quit_ask {
            ask.dialog = wanted;
        }
        self.refresh_quit_dialog();
    }

    /// Quitting's share of a key press, or of a pick in the menu bar
    /// of an item with no key (`key` is `None`). True when it was
    /// taken.
    ///
    /// The Quit action runs from anywhere, under an overlay too; a
    /// Quit key that is a repeat of one held down is dropped, since
    /// a repeat is never a press. With the dialog up everything else
    /// is taken as well: Enter and Esc answer, and no other key does
    /// anything, so nothing reaches a shell or runs behind it.
    pub(super) fn quit_takes(&mut self, key: Option<&KeyInput>, action: Option<Action>) -> bool {
        if let Some(quit) = action.filter(|action| action.is_quit()) {
            if !key.is_some_and(|key| key.repeat) {
                self.run_action(quit);
            }
            return true;
        }
        if !self.asking_to_quit() {
            return false;
        }
        match key.map(|key| &key.logical) {
            Some(Key::Named(NamedKey::Enter)) => self.answer_quit(),
            Some(Key::Named(NamedKey::Escape)) => self.cancel_quit(),
            Some(_) | None => {}
        }
        true
    }

    /// What of the question the pointer is over.
    fn quit_dialog_under_pointer(&self) -> DialogHit {
        let at = self.mouse.last_cursor_pos;
        match &self.view.renderer {
            Some(renderer) if self.mouse.in_window => {
                renderer.dialog_hit(num::f32_from_f64(at.x), num::f32_from_f64(at.y))
            }
            _ => DialogHit::Outside,
        }
    }

    /// The pointer moved with the question up: mark the button
    /// under it.
    pub(super) fn point_at_quit_dialog(&mut self) {
        let over = self.quit_dialog_under_pointer();
        let hover = match over {
            DialogHit::Confirm | DialogHit::Cancel => Some(over),
            DialogHit::Outside | DialogHit::Panel => None,
        };
        if let Some(strip) = &mut self.dialog_drawn {
            strip.hover = hover;
        }
        let changed = self
            .view
            .renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_dialog_hover(over));
        if changed {
            self.view.request_redraw();
        }
    }

    /// A mouse press with the question up. The left button on a
    /// button answers; any other press, on the box or off it, does
    /// nothing and reaches nothing behind.
    pub(super) fn press_quit_dialog(&mut self, button: flux_types::Button) {
        if button != flux_types::Button::Left {
            return;
        }
        match self.quit_dialog_under_pointer() {
            DialogHit::Confirm => self.answer_quit(),
            DialogHit::Cancel => self.cancel_quit(),
            DialogHit::Panel | DialogHit::Outside => {}
        }
    }

    /// The question as drawn, for tests.
    #[cfg(test)]
    pub(crate) fn quit_question(&self) -> Option<&Dialog> {
        self.overlays.quit_ask.as_ref().map(|ask| &ask.dialog)
    }
}

/// The Quit action, found by asking each action whether it quits.
fn quit_action() -> Option<Action> {
    Action::ALL.iter().copied().find(|action| action.is_quit())
}
