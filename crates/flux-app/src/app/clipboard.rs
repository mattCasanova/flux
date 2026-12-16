//! System clipboard integration — copy and paste.
//!
//! Paste routes into the editor (cooked) or the PTY with
//! bracketed-paste markers (raw). Copy pulls the active mouse
//! selection's text out of the grid snapshot. A program in a pane
//! may copy too (OSC 52), if the config lets it; none may paste.

use flux_terminal::clipboard::{ClipboardAsk, MOST_BYTES};

use super::{App, Desktop};

/// The log says the first refusal of a kind in a pane, and then
/// every one that is a multiple of this.
const SAY_EVERY: u64 = 1000;

/// Count one more refusal. `Some(words)` when the log is to say it
/// (the first, and each [`SAY_EVERY`]th): the words tell how many
/// there have been.
fn worth_saying(count: &mut u64) -> Option<String> {
    *count += 1;
    (*count == 1 || count.is_multiple_of(SAY_EVERY)).then(|| {
        format!(
            "Refusal {count} of this kind in the pane; the first and every {SAY_EVERY}th are logged"
        )
    })
}

/// The programs in `pane` asked these things of the clipboard (OSC
/// 52) in one batch of output, oldest first. `allowed` is
/// `[terminal] osc52_write`.
///
/// Of the writes that are let through, the last is carried out,
/// through `desktop` as every copy is: the ones before it would
/// have been replaced at once. It is noted in the log by its size:
/// the text itself may be private and is never logged.
///
/// With writes off, every write is refused; one that could not be
/// read has its own warning all the same. A read is refused
/// whatever the setting, and nothing is written back to the
/// program: what is on the clipboard is the user's, and Flux hands
/// it to no program. A refusal is logged the first time for its
/// reason in a pane, and then every [`SAY_EVERY`]th.
pub(super) fn programs_asked(
    pane: &mut crate::mux::Pane,
    asks: Vec<ClipboardAsk>,
    allowed: bool,
    desktop: &mut Desktop,
) {
    let mut writes = 0usize;
    let mut last = None;
    for ask in asks {
        if let Some(text) = text_to_write(pane, ask, allowed) {
            writes += 1;
            last = Some(text);
        }
    }
    let Some(text) = last else {
        return;
    };
    let (id, bytes) = (pane.id, text.len());
    // Said once the clipboard has the text, not before.
    if !desktop.set_clipboard_text(text) {
        log::warn!(
            "pane {id}: a program asked to put {bytes} bytes on the clipboard (OSC 52), and the clipboard did not take them"
        );
        return;
    }
    if writes == 1 {
        log::info!("pane {id}: a program put {bytes} bytes on the clipboard (OSC 52)");
    } else {
        log::info!(
            "pane {id}: a program put {bytes} bytes on the clipboard (OSC 52): the last of {writes} writes in one batch of output, in place of the {} before it",
            writes - 1
        );
    }
}

/// The text `ask` is to put on the clipboard, if it is a write that
/// is let through. Anything else is refused here, counted for the
/// pane, and said in the log when it is worth saying.
fn text_to_write(pane: &mut crate::mux::Pane, ask: ClipboardAsk, allowed: bool) -> Option<String> {
    let id = pane.id;
    let refused = &mut pane.clipboard_refused;
    match ask {
        ClipboardAsk::Read => {
            if let Some(count) = worth_saying(&mut refused.reads) {
                log::info!(
                    "pane {id}: a program asked to read the clipboard (OSC 52) and was refused: Flux hands the clipboard to no program. {count}"
                );
            }
        }
        // A fault in the program whatever the setting: said before
        // the setting is looked at.
        ClipboardAsk::Unreadable(why) => {
            if let Some(count) = worth_saying(&mut refused.unreadable) {
                log::warn!(
                    "pane {id}: a program asked to write the clipboard (OSC 52) and was refused: {why}. {count}"
                );
            }
        }
        ClipboardAsk::Write(_) | ClipboardAsk::TooLong(_) if !allowed => {
            if let Some(count) = worth_saying(&mut refused.writes_off) {
                log::info!(
                    "pane {id}: a program asked to write the clipboard (OSC 52) and was refused: `[terminal] osc52_write` is off. {count}"
                );
            }
        }
        ClipboardAsk::TooLong(bytes) => {
            if let Some(count) = worth_saying(&mut refused.too_long) {
                log::warn!(
                    "pane {id}: a program asked to put {bytes} bytes on the clipboard (OSC 52) and was refused: the most is {MOST_BYTES}. {count}"
                );
            }
        }
        ClipboardAsk::Write(text) => return Some(text),
    }
    None
}

impl App {
    /// Copy the active selection to the system clipboard. Returns true
    /// if a selection consumed the chord; false lets the caller fall
    /// through to whatever the key would otherwise do. The text comes
    /// from the terminal's content-anchored selection, so it can span
    /// scrollback well beyond the visible screen.
    pub(super) fn handle_copy(&mut self) -> bool {
        let text = self
            .term
            .terminal()
            .and_then(flux_terminal::state::TerminalState::selection_text)
            .or_else(|| {
                self.term
                    .terminal()
                    .and_then(flux_terminal::state::TerminalState::selected_block_text)
            });
        let Some(text) = text else {
            return false;
        };
        self.desktop.set_clipboard_text(text);
        true
    }

    /// Read the system clipboard and route the text into the editor (when
    /// the editor owns the keyboard) or the PTY (alt-screen programs and
    /// executing commands). On the PTY path we wrap the payload in the
    /// bracketed-paste markers when the child program has enabled that
    /// mode, so vim et al can distinguish a paste from typed input.
    pub(super) fn handle_paste(&mut self) {
        let text = match self.desktop.clipboard_text() {
            Some(t) if !t.is_empty() => t,
            _ => return,
        };

        let pty_owns = self.term.raw_mode()
            || self
                .term
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::is_executing);
        if pty_owns {
            let now = self.now();
            if let Some(pane) = self.term.pane_mut() {
                pane.paste(&text, now);
            }
        } else {
            // Multi-line paste: normalize \r\n to \n, strip trailing \r.
            let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
            if let Some(editor) = self.term.input_mut() {
                editor.insert_str(&normalized);
            }
            // As typing does: the block that was picked out (and
            // copied from, often) is let go.
            if let Some(pane) = self.term.pane_mut()
                && pane.terminal.has_block_selection()
            {
                pane.terminal.clear_block_selection();
                self.update_display();
            }
            self.update_input_display();
        }

        self.view.request_redraw();
    }

    /// Copy the most recent finished block's output — no selection
    /// needed (Cmd+Shift+C). Returns false when there is none.
    pub(super) fn copy_last_block_output(&mut self) -> bool {
        let Some(text) = self
            .term
            .terminal()
            .and_then(flux_terminal::state::TerminalState::last_block_output)
        else {
            return false;
        };
        self.desktop.set_clipboard_text(text);
        true
    }
}
