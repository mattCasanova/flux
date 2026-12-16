//! Quitting: what is still running, the question asked before a
//! quit that would end it, and the answers.
//!
//! Every way of asking Flux to quit that Flux sees ends in
//! [`App::request_quit`]: the Quit action (its key, the menu bar, the
//! palette) and the window's close button. With nothing to ask about
//! it quits at once. Otherwise a dialog names what is running, and
//! until it is answered every key and click is the dialog's.
//!
//! What Flux does not see is not asked about: a signal, and the
//! system ending the app at logout or shutdown.

use std::time::{Duration, Instant};

use flux_renderer::{Dialog, DialogHit};
use flux_types::num;
use winit::keyboard::{Key, NamedKey};

use super::sidebar::tab_name;
use super::{App, KeyInput};
use crate::config::ConfirmQuit;
use crate::keys::Action;
use crate::mux::Pane;

/// The most running commands the question names; the rest are
/// counted in one more line.
const NAMED: usize = 4;

/// How long after quitting was last asked for an answer of "quit" is
/// not taken. A held Cmd+Q repeats, and so asks again and again: the
/// second of those must not be the answer to the first. Longer than
/// the wait before a held key repeats, and than a double-click.
pub(crate) const QUIT_SETTLE: Duration = Duration::from_millis(600);

/// The question on screen, and when quitting was last asked for.
pub(crate) struct QuitAsk {
    dialog: Dialog,
    asked: Instant,
}

/// Whether something is running in `pane` that closing it would end:
/// a command the shell has started and not finished, or a
/// full-screen program. A shell that does not say when its commands
/// start and end is asked of the system: anything but the shell in
/// front counts. An idle prompt does not.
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

    /// Whether the question is on screen.
    pub(crate) const fn asking_to_quit(&self) -> bool {
        self.overlays.quit_ask.is_some()
    }

    /// Flux was asked to quit: by the Quit action or the window's
    /// close button. Quits at once when `[window] confirm_quit` does
    /// not call for a question; otherwise asks. Asked again while
    /// the question is up, it takes that as "quit" (see
    /// [`QUIT_SETTLE`]).
    pub(crate) fn request_quit(&mut self) {
        let now = self.now();
        if let Some(ask) = &mut self.overlays.quit_ask {
            if now.saturating_duration_since(ask.asked) >= QUIT_SETTLE {
                self.quit_now();
            } else {
                ask.asked = now;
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
            return self.quit_now();
        }
        // Nothing else stays open under the question.
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.overlays.quit_ask = Some(QuitAsk {
            dialog: question(&running),
            asked: now,
        });
        self.aim_rail();
        self.refresh_quit_dialog();
    }

    /// Quit: the event loop ends after the event in hand, and saves
    /// the session on its way out as on every other way out.
    fn quit_now(&mut self) {
        self.quitting = true;
        self.view.request_redraw();
    }

    /// "Quit anyway", by Enter or the button. Not taken in the
    /// moment after the question went up: a key already on its way
    /// down was not an answer to it.
    fn answer_quit(&mut self) {
        let now = self.now();
        let settled = self
            .overlays
            .quit_ask
            .as_ref()
            .is_some_and(|ask| now.saturating_duration_since(ask.asked) >= QUIT_SETTLE);
        if settled {
            self.quit_now();
        }
    }

    /// "Cancel": take the question down and carry on.
    fn cancel_quit(&mut self) {
        self.overlays.quit_ask = None;
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_dialog(None);
        }
        // The pointer may be on the sidebar.
        self.set_sidebar_hover(self.tab_under_pointer());
        self.aim_rail();
        self.view.request_redraw();
    }

    /// Draw the question as it stands, or nothing with none. Also
    /// called after a resize and a change of theme, with the overlays.
    pub(super) fn refresh_quit_dialog(&mut self) {
        let (Some(ask), Some(renderer)) = (&self.overlays.quit_ask, &mut self.view.renderer) else {
            return;
        };
        renderer.set_dialog(Some(&ask.dialog));
        self.point_at_quit_dialog();
        self.view.request_redraw();
    }

    /// Quitting's share of a key press, or of a pick in the menu bar
    /// of an item with no key (`key` is `None`). True when it was
    /// taken.
    ///
    /// The Quit action runs from anywhere, under an overlay too.
    /// With the question up everything else is taken as well: Enter
    /// and Esc answer, and no other key does anything, so nothing
    /// reaches a shell or runs behind the dialog.
    pub(super) fn quit_takes(&mut self, key: Option<&KeyInput>, action: Option<Action>) -> bool {
        if let Some(quit) = action.filter(|action| action.is_quit()) {
            self.run_action(quit);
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
    pub(super) fn press_quit_dialog(&mut self, button: winit::event::MouseButton) {
        if button != winit::event::MouseButton::Left {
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
