//! System clipboard integration — copy and paste.
//!
//! Paste routes into the editor (cooked) or the PTY with
//! bracketed-paste markers (raw). Copy pulls the active mouse
//! selection's text out of the grid snapshot.

use super::App;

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
