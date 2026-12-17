//! System clipboard integration — copy and paste.
//!
//! Paste routes into the editor (cooked) or the PTY with
//! bracketed-paste markers (raw). Files copied in the Finder paste as
//! their paths, typed as a drop of them is (`file_drop.rs`), and a
//! picture alone gets a notice. Copy pulls the active mouse
//! selection's text out of the grid snapshot. A program in a pane
//! may copy too (OSC 52), if the config lets it; none may paste.

use flux_mux::ClipboardWrite;
use flux_renderer::NoticeTone;
use flux_terminal::clipboard::{ClipboardAsk, MOST_BYTES};

use super::desktop::Failed;
use super::{App, Desktop};

/// What Cmd+V says when the clipboard holds a picture and no text:
/// Flux pastes no picture, and a program that takes them (Claude
/// Code) reads the clipboard itself when Ctrl+V reaches it.
const PICTURE_ONLY: &str =
    "the clipboard holds a picture: Ctrl+V pastes it into a program that takes pictures";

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
/// 52) in one batch of output, read at `now`, oldest first.
/// `allowed` is `[terminal] osc52_write`.
///
/// Of the writes that are let through, only the last counts: the
/// ones before it would have been replaced at once. It is carried
/// out here if the pane has written nothing for a window of time
/// (`flux_mux::CLIPBOARD_WINDOW`); inside the window it waits, in
/// place of any write already waiting, for [`App::run_timers`] to
/// carry it out when the window ends. So a program that writes
/// without end, a read at a time, costs one write a window, and its
/// last write is never lost.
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
    now: std::time::Instant,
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
    if let Some(write) = pane.clipboard_writes.wrote(text, writes, now) {
        carry_out(pane.id, write, desktop);
    }
}

/// Carry out the write of `pane` that waited, if its window has
/// ended by `now`. When the timers are to look again: the end of
/// the window of a write still waiting.
///
/// Writes switched off since it was asked for: it is refused, as a
/// write asked for now would be.
pub(super) fn write_that_waited(
    pane: &mut crate::mux::Pane,
    allowed: bool,
    desktop: &mut Desktop,
    now: std::time::Instant,
) -> Option<std::time::Instant> {
    if let Some(write) = pane.clipboard_writes.due(now) {
        match text_to_write(pane, ClipboardAsk::Write(write.text), allowed) {
            Some(text) => carry_out(pane.id, ClipboardWrite { text, ..write }, desktop),
            None => log::debug!("pane {}: the write that waited is dropped", pane.id),
        }
    }
    pane.clipboard_writes.deadline()
}

/// The shell of `pane` has ended: the write that waited is carried
/// out now, for the pane has no later moment.
pub(super) fn last_write_of_a_pane_that_ended(pane: &mut crate::mux::Pane, desktop: &mut Desktop) {
    if let Some(write) = pane.clipboard_writes.take_waiting() {
        carry_out(pane.id, write, desktop);
    }
}

/// Put `write`, asked for by a program in pane `id`, on the
/// clipboard, through `desktop` as every copy is. It is noted in
/// the log by its size, and by how many writes it replaced: the
/// text itself may be private and is never logged.
fn carry_out(id: u64, write: ClipboardWrite, desktop: &mut Desktop) {
    let ClipboardWrite { text, writes } = write;
    let bytes = text.len();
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
            "pane {id}: a program put {bytes} bytes on the clipboard (OSC 52): the last of {writes} writes, in place of the {} before it",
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

    /// Paste what the system clipboard holds, in this order: the
    /// paths of files copied in the Finder, typed as a drop of them
    /// is (`paste_paths`); else its text; else, for a picture alone,
    /// a notice that says which key pastes one; else nothing.
    ///
    /// Files come before text: the text of a copied file is only its
    /// name. The picture is asked for last: the system's clipboard reads
    /// one whole to say it is there.
    ///
    /// A read that fails has said why; the board is asked nothing more
    /// for this press, so a board that will not open says it once.
    pub(super) fn handle_paste(&mut self) {
        let files = match self.desktop.clipboard_files() {
            Ok(files) => files,
            Err(Failed) => return,
        };
        if let Some(files) = files.filter(|f| !f.is_empty()) {
            return self.paste_paths(&files);
        }
        let text = match self.desktop.clipboard_text() {
            Ok(text) => text,
            Err(Failed) => return,
        };
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            // Into the box, a line break is `\n`, as Shift+Enter
            // types it.
            let text = if self.term.pty_owns_keyboard() {
                text
            } else {
                text.replace("\r\n", "\n").replace('\r', "\n")
            };
            return self.paste_text(&text);
        }
        if self.desktop.clipboard_has_picture() {
            log::info!("the clipboard holds a picture and no text: nothing is pasted");
            return self.flash_notice(PICTURE_ONLY.to_string(), NoticeTone::Info);
        }
        log::debug!("the clipboard holds nothing to paste");
    }

    /// `text` arrives as a paste. A program with the keys gets it as
    /// one, in the bracketed-paste marks if it asked for them, so vim
    /// and the like tell it from typing. At the prompt it goes into
    /// the box at the cursor as it is, one edit that one undo takes
    /// back.
    pub(super) fn paste_text(&mut self, text: &str) {
        if self.term.pty_owns_keyboard() {
            let now = self.now();
            if let Some(pane) = self.term.pane_mut() {
                pane.paste(text, now);
            }
        } else {
            if let Some(editor) = self.term.input_mut() {
                editor.insert_str(text);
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

    /// Carry out every pane's clipboard write whose window has ended
    /// by `now`. When to look again, if a write still waits.
    pub(super) fn carry_out_clipboard_writes(
        &mut self,
        now: std::time::Instant,
    ) -> Option<std::time::Instant> {
        let allowed = self.prefs.config.terminal.osc52_write;
        let desktop = &mut self.desktop;
        self.term
            .mux
            .all_panes_mut()
            .into_iter()
            .filter_map(|(_, pane)| write_that_waited(pane, allowed, desktop, now))
            .min()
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
