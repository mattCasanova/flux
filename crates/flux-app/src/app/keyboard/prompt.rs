//! Keys at the prompt, when the editor owns the keyboard: editing,
//! Enter, history, the arrows and Escape.

use flux_types::NamedKey;

use super::super::{App, KeyInput, PopupState};
use super::is_modifier;

impl App {
    /// Cooked-mode key handling — keystrokes go through the Flux input editor,
    /// Enter submits the composed line, `Ctrl+<letter>` bypasses the editor.
    ///
    /// `in_search`: a search of the history was on when the key came.
    /// Past the search, the key has ended it (here, or before as an
    /// action), and it takes nothing offered after the cursor: the box
    /// showed the search, so what is offered was not on screen.
    pub(super) fn handle_keyboard_cooked(&mut self, event: &KeyInput, in_search: bool) {
        use flux_input::InputEditor;
        use flux_types::Key;

        // A search of the history has the keys first.
        if self.term.searching_history() && self.key_in_history_search(event) {
            return;
        }
        // Ctrl+R starts one. It takes the keys, so a completion menu
        // that is up goes.
        if event.text.as_deref() == Some("\x12") && !self.modifiers.super_key() {
            if matches!(self.overlays.popup, PopupState::Autocomplete) {
                self.dismiss_popup();
            }
            self.take_in_shell_history();
            self.edit_input(false, InputEditor::search_start);
            return;
        }

        let Key::Named(named) = &event.logical else {
            return self.type_at_prompt(event.text.as_deref());
        };
        self.named_at_prompt(*named, event.text.as_deref(), in_search);
    }

    /// A named key at the prompt: edit, submit, or type its text.
    fn named_at_prompt(&mut self, named: NamedKey, text: Option<&str>, in_search: bool) {
        use flux_input::InputEditor;
        match named {
            NamedKey::Enter => self.enter_at_prompt(),
            // Tab summons the autocomplete popup (when it's open, the
            // popup intercept handles Tab as "commit"). Always
            // swallowed in cooked mode — sending \t to the shell would
            // trigger the shell's own completion under our editor.
            NamedKey::Tab => self.open_autocomplete(),
            NamedKey::Backspace => self.edit_input(true, InputEditor::backspace),
            NamedKey::Delete => self.edit_input(true, InputEditor::delete_forward),
            NamedKey::ArrowLeft => self.edit_input(false, InputEditor::move_left),
            NamedKey::ArrowRight => self.take_or_move(in_search, true, InputEditor::move_right),
            NamedKey::Home => self.edit_input(false, InputEditor::home_line),
            NamedKey::End => self.take_or_move(in_search, false, InputEditor::end_line),
            NamedKey::ArrowUp => self.arrow_up_at_prompt(),
            NamedKey::ArrowDown => self.arrow_down_at_prompt(),
            NamedKey::Escape => {
                if !self.escape_at_prompt() {
                    // Nothing to dismiss: the key's text (ESC) goes on
                    // to the shell like any other control byte.
                    self.type_at_prompt(text);
                }
            }
            // Every other named key types its text.
            NamedKey::Space
            | NamedKey::Insert
            | NamedKey::PageUp
            | NamedKey::PageDown
            | NamedKey::F1
            | NamedKey::F2
            | NamedKey::F3
            | NamedKey::F4
            | NamedKey::F5
            | NamedKey::F6
            | NamedKey::F7
            | NamedKey::F8
            | NamedKey::F9
            | NamedKey::F10
            | NamedKey::F11
            | NamedKey::F12
            | NamedKey::Shift
            | NamedKey::Control
            | NamedKey::Alt
            | NamedKey::AltGraph
            | NamedKey::Super
            | NamedKey::Meta
            | NamedKey::Hyper
            | NamedKey::CapsLock
            | NamedKey::Fn
            | NamedKey::FnLock
            | NamedKey::NumLock
            | NamedKey::ScrollLock
            | NamedKey::Symbol
            | NamedKey::SymbolLock
            | NamedKey::Other => self.type_at_prompt(text),
        }
    }

    /// Apply one edit to the focused pane's input box and redraw it.
    /// `refilter` re-filters an open completion menu — for edits that
    /// change the text, not ones that only move the cursor.
    pub(in crate::app) fn edit_input(
        &mut self,
        refilter: bool,
        edit: impl FnOnce(&mut flux_input::InputEditor),
    ) {
        if let Some(editor) = self.term.input_mut() {
            edit(editor);
        }
        self.update_input_display();
        if refilter {
            self.maybe_update_autocomplete();
        }
        self.view.request_redraw();
    }

    /// Whether the input box may offer the rest of a past command
    /// after its cursor: not while the completion menu is up. Right
    /// and End are not the menu's keys and fall through to the box,
    /// where they would take what the menu hides. What is drawn and
    /// what the keys take both ask here.
    pub(in crate::app) const fn may_suggest(&self) -> bool {
        !matches!(self.overlays.popup, PopupState::Autocomplete)
    }

    /// Right and End at the prompt. Bare, each takes the whole of what
    /// the box offers after its cursor, the rest of a past command;
    /// with Alt, Right (`alt_takes_word`) takes its next word. With
    /// nothing offered, or any other modifier held, the key moves as
    /// it always has: `step`. So it does when it ended a search of the
    /// history (`ended_search`): what is offered was not on screen.
    fn take_or_move(
        &mut self,
        ended_search: bool,
        alt_takes_word: bool,
        step: fn(&mut flux_input::InputEditor),
    ) {
        use flux_input::InputEditor;
        let held = self.modifiers;
        let take: Option<fn(&mut InputEditor) -> bool> = if ended_search || !self.may_suggest() {
            None
        } else if held.is_empty() {
            Some(InputEditor::take_suggestion)
        } else if alt_takes_word && held == flux_types::Modifiers::ALT {
            Some(InputEditor::take_suggested_word)
        } else {
            None
        };
        self.edit_input(false, |editor| {
            if !take.is_some_and(|take| take(editor)) {
                step(editor);
            }
        });
    }

    /// Enter at the prompt: Shift+Enter adds a line, Enter submits.
    fn enter_at_prompt(&mut self) {
        if self.modifiers.shift_key() {
            return self.edit_input(false, |editor| {
                editor.insert_newline();
            });
        }
        self.submit_prompt_line();
    }

    /// Send the focused pane's line to its shell, and empty the box.
    pub(in crate::app) fn submit_prompt_line(&mut self) {
        // Submitting a command returns the viewport to the live tail —
        // standard "typing brings you back".
        self.snap_to_bottom();
        self.clear_selection();
        // The command's own block is what matters next: one picked
        // out before is let go, and with it the arrows.
        if let Some(pane) = self.term.pane_mut()
            && pane.terminal.has_block_selection()
        {
            pane.terminal.clear_block_selection();
            self.update_display();
        }
        let line = self
            .term
            .input_mut()
            .map(flux_input::InputEditor::take_line)
            .unwrap_or_default();
        // Empty Enter at an integrated prompt is a no-op (Warp
        // behavior) — sending \r would mint a bare header-only block
        // for nothing. It leaves what waits as it was: a line the
        // shell has not read yet is still kept by its own start; one
        // the shell put back on its own line to be looked over
        // (bash's histverify and histreedit, zsh's HIST_VERIFY)
        // already costs the next block its line.
        let nothing_to_run = line.is_empty()
            && self
                .term
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::integration_active);
        let now = self.now();
        if !nothing_to_run {
            self.hand_git_to_the_shell();
            if let Some(pane) = self.term.pane_mut() {
                pane.submit(&line, now);
            }
        }
        self.update_input_display();
        self.view.request_redraw();
    }

    /// Read the shell's history file if it has changed, for what
    /// other terminals have run since it was last read. Done as a
    /// walk back through history starts, never during one: the
    /// commands are added at the end, under where the walk begins.
    fn take_in_shell_history(&mut self) {
        if self
            .term
            .input_ref()
            .is_some_and(flux_input::InputEditor::is_in_history_recall)
        {
            return;
        }
        self.typing.take_in_shell_history();
    }

    /// A key pressed while the history is being searched. Typing
    /// narrows the search, the arrows (and Ctrl+R again) move through
    /// what matches, Esc gives it up. True if the search took the
    /// key; any other key ends the search with the command stood on
    /// left in the box, and is then handled as usual — so Enter runs
    /// it, and Left starts editing it — but for taking what is
    /// offered after the cursor (see [`Self::handle_keyboard_cooked`]).
    fn key_in_history_search(&mut self, event: &KeyInput) -> bool {
        use flux_types::Key;
        let typed = event.text.as_deref().filter(|text| {
            !text.is_empty()
                && !text.chars().any(char::is_control)
                && !self.modifiers.super_key()
                && !self.modifiers.control_key()
        });
        match (&event.logical, event.text.as_deref()) {
            // A modifier going down is a key press of its own, before
            // the key it modifies; so is the first half of an accent.
            // Neither is a key the search was waiting for.
            (Key::Dead(_), _) => {}
            (Key::Named(named), _) if is_modifier(*named) => {}
            (Key::Named(NamedKey::Escape), _) => {
                self.edit_input(false, flux_input::InputEditor::cancel_history_recall);
            }
            (Key::Named(NamedKey::Backspace), _) => {
                self.edit_input(false, flux_input::InputEditor::search_backspace);
            }
            (Key::Named(NamedKey::ArrowUp), _) | (_, Some("\x12")) => {
                self.edit_input(false, |editor| editor.search_step(-1));
            }
            (Key::Named(NamedKey::ArrowDown), _) => {
                self.edit_input(false, |editor| editor.search_step(1));
            }
            (Key::Character(_) | Key::Named(NamedKey::Space), _) if typed.is_some() => {
                let text = typed.unwrap_or_default().to_string();
                self.edit_input(false, |editor| editor.search_type(&text));
            }
            (key, _) => {
                let mut kept = false;
                self.edit_input(false, |editor| kept = editor.search_keep());
                // Nothing matched, so there is no command stood on:
                // Enter ends the search and runs nothing. (What was
                // being typed is back in the box, not what the box
                // showed a moment ago.)
                return !kept && *key == Key::Named(NamedKey::Enter);
            }
        }
        true
    }

    /// Up: recall the previous command, unless the cursor is on a
    /// lower line of a multi-line edit — then it moves up a line.
    /// Up with a leader gets here too when no action took it: none is
    /// bound to it, or its action declined, as a pane focus move does
    /// with one pane. (A move up the list takes its key.)
    fn arrow_up_at_prompt(&mut self) {
        if self.arrow_moves_block_selection(-1) {
            return;
        }
        let on_first_line = self.term.input_ref().is_none_or(|e| e.cursor_line() == 0);
        if on_first_line {
            self.take_in_shell_history();
        }
        self.edit_input(false, |editor| {
            if on_first_line {
                editor.history_prev();
            } else {
                editor.move_up();
            }
        });
    }

    /// Down: the mirror of Up — next command from the last line,
    /// otherwise down a line.
    fn arrow_down_at_prompt(&mut self) {
        if self.arrow_moves_block_selection(1) {
            return;
        }
        let on_last_line = self
            .term
            .input_ref()
            .is_none_or(|e| e.cursor_line() + 1 == e.line_count());
        self.edit_input(false, |editor| {
            if on_last_line {
                editor.history_next();
            } else {
                editor.move_down();
            }
        });
    }

    /// With a block of output selected (it was clicked) and nothing
    /// in the input box, the arrows belong to the blocks: Up and
    /// Down move the selection from one to the next. Down from the
    /// newest block lets go, and the arrows are the input box's
    /// again. So do Esc, a click on the input box, typing or pasting
    /// into it, and running a command. With text in the box the
    /// arrows are always the box's: they move in it. True if the
    /// arrow was taken.
    fn arrow_moves_block_selection(&mut self, step: i32) -> bool {
        if !self
            .term
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_block_selection)
            || self
                .term
                .input_ref()
                .is_some_and(|e| !e.buffer().is_empty())
        {
            return false;
        }
        let moved = self
            .term
            .pane_mut()
            .is_some_and(|pane| pane.terminal.select_block_step(step));
        if !moved
            && step > 0
            && let Some(pane) = self.term.pane_mut()
        {
            pane.terminal.clear_block_selection();
        }
        self.update_display();
        self.view.request_redraw();
        true
    }

    /// Escape dismisses one thing, in this order: a history recall, a
    /// text selection, a block highlight. False when there was
    /// nothing to dismiss.
    fn escape_at_prompt(&mut self) -> bool {
        if self
            .term
            .input_ref()
            .is_some_and(flux_input::InputEditor::is_in_history_recall)
        {
            self.edit_input(false, |editor| {
                editor.cancel_history_recall();
            });
            return true;
        }
        if self
            .term
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_selection)
        {
            self.clear_selection();
            return true;
        }
        if self
            .term
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_block_selection)
        {
            if let Some(pane) = self.term.pane_mut() {
                pane.terminal.clear_block_selection();
            }
            self.update_display();
            self.view.request_redraw();
            return true;
        }
        false
    }

    /// A key that carries text, at the prompt: printable text goes
    /// into the input box, a control byte goes to the shell.
    fn type_at_prompt(&mut self, text: Option<&str>) {
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return;
        };

        // Cmd-chords are app/window shortcuts, never text. macOS still
        // reports the plain letter as the key's text with Cmd held, so
        // without this guard Cmd+C (no selection), Cmd+W, Cmd+S, etc.
        // would type their letter into the editor. Matches iTerm:
        // unbound Cmd-chords are swallowed. (Ctrl combos are unaffected
        // — they arrive as control codes and still reach the PTY.)
        if self.modifiers.super_key() {
            return;
        }

        let control = match text.as_bytes() {
            [byte] if *byte < 0x20 || *byte == 0x7f => Some(*byte),
            _ => None,
        };
        if let Some(byte) = control {
            // Ctrl+C abandons what was typed, as it does in a shell.
            if byte == 0x03 {
                if let Some(editor) = self.term.input_mut() {
                    editor.clear();
                }
                self.update_input_display();
            }
            let now = self.now();
            if let Some(pane) = self.term.pane_mut() {
                pane.send(text.as_bytes(), now);
            }
        } else {
            // Typing means the user has moved on — stale selections go,
            // and with the block selection the arrows come back to
            // the input box.
            self.clear_selection();
            if let Some(pane) = self.term.pane_mut()
                && pane.terminal.has_block_selection()
            {
                pane.terminal.clear_block_selection();
                self.update_display();
            }
            if let Some(editor) = self.term.input_mut() {
                editor.insert_str(text);
            }
            self.update_input_display();
            self.maybe_update_autocomplete();
        }

        self.view.request_redraw();
    }
}
