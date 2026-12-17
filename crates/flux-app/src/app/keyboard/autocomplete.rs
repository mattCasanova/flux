//! Keys while the completion menu is open, and what opens, filters
//! and commits it.

use flux_input::Autocomplete;

use super::super::{App, KeyInput, PopupState};

impl App {
    /// Handle a key while the autocomplete popup is active. Returns
    /// `true` if the key was consumed (caller should not process it
    /// further).
    pub(super) fn handle_autocomplete_key(&mut self, event: &KeyInput) -> bool {
        use winit::keyboard::{Key, NamedKey};

        if !self.typing.autocomplete.active() {
            return false;
        }

        match &event.logical {
            Key::Named(NamedKey::ArrowUp) => {
                self.typing.autocomplete.select_prev();
                self.update_input_display();
                self.view.request_redraw();
                true
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.typing.autocomplete.select_next();
                self.update_input_display();
                self.view.request_redraw();
                true
            }
            Key::Named(NamedKey::Tab) => {
                // Tab cycles through the open menu (Shift+Tab backwards)
                // — Warp behavior. Enter is what accepts.
                if self.modifiers.shift_key() {
                    self.typing.autocomplete.cycle_prev();
                } else {
                    self.typing.autocomplete.cycle_next();
                }
                self.update_input_display();
                self.view.request_redraw();
                true
            }
            Key::Named(NamedKey::Enter) => {
                // Enter fills in the picked candidate and stops — it
                // does NOT run the command. (The menu only exists
                // because the user summoned it with Tab, so Enter here
                // unambiguously means "that one".) Tab again descends.
                self.commit_autocomplete_selection();
                true
            }
            Key::Named(NamedKey::Escape) => {
                if std::mem::take(&mut self.typing.cd_on_pick)
                    && let Some(editor) = self.term.input_mut()
                {
                    editor.clear();
                }
                self.typing.autocomplete.dismiss();
                self.overlays.popup = PopupState::Hidden;
                self.update_input_display();
                self.view.request_redraw();
                true
            }
            _ => {
                // Let the key fall through to normal text input.
                // After the text is inserted, handle_keyboard_cooked
                // calls maybe_update_autocomplete to re-filter.
                false
            }
        }
    }

    /// Re-filter the popup after an edit — only when it's already open.
    /// The popup never opens itself; Tab summons it (Warp model: typing
    /// is quiet, Enter always submits, completion is explicit).
    pub(in crate::app) fn maybe_update_autocomplete(&mut self) {
        if matches!(self.overlays.popup, PopupState::Autocomplete)
            && self.typing.autocomplete.active()
        {
            let Some((buffer, cursor)) = self.typed_line() else {
                return;
            };
            if !self.typing.autocomplete.update_filter(&buffer, cursor) {
                self.overlays.popup = PopupState::Hidden;
            }
            self.update_input_display();
        }
    }

    /// The line in the focused pane's editor and where its cursor
    /// is, in bytes. `None` with no pane in focus.
    pub(in crate::app) fn typed_line(&self) -> Option<(String, usize)> {
        let editor = self.term.input_ref()?;
        Some((editor.buffer().to_string(), editor.cursor()))
    }

    /// Summon the autocomplete popup at the cursor (Tab in cooked
    /// mode). A single match skips the menu and completes inline.
    pub(super) fn open_autocomplete(&mut self) {
        self.summon_menu(false);
    }

    /// Summon the menu for the word at the cursor. With `runs` (the
    /// strip's folder) a pick runs the line, and a single match is
    /// shown as a menu too: a click is not a pick. Without, a single
    /// match is completed inline.
    pub(in crate::app) fn summon_menu(&mut self, runs: bool) {
        self.typing.cd_on_pick = runs;
        let Some((buffer, cursor)) = self.typed_line() else {
            return;
        };

        let Some(token) = Autocomplete::should_trigger(&buffer, cursor) else {
            return;
        };
        // The shell's own folder, as it last said (OSC 7): a relative
        // path is looked up there. Not known until it has said so;
        // then only a path from the root can be completed, and the
        // rest is an error, said once below.
        let cwd = self
            .term
            .terminal()
            .and_then(|t| t.cwd())
            .map(std::path::Path::to_path_buf);
        self.typing
            .autocomplete
            .set_show_hidden(self.prefs.config.completion.show_hidden);
        match self.typing.autocomplete.trigger(cwd.as_deref(), &token) {
            Ok(()) if self.typing.autocomplete.active() => {
                if self.typing.autocomplete.visible_len() == 1 && !runs {
                    // Exactly one option — no reason to show a menu.
                    self.commit_autocomplete_selection();
                } else {
                    self.overlays.popup = PopupState::Autocomplete;
                    self.update_input_display();
                    self.view.request_redraw();
                }
            }
            Ok(()) => {}
            Err(e @ flux_input::TriggerError::ShellFolderUnknown) => self.say_folder_unknown(&e),
            Err(e @ flux_input::TriggerError::Io(_)) => {
                log::warn!("nothing is offered to complete: {e}");
            }
        }
    }

    /// Say in the log, once for the focused pane, that its shell has
    /// not said which folder it is in. Every Tab at a relative word
    /// there would say it again; and what was typed is not the
    /// log's to keep.
    fn say_folder_unknown(&mut self, why: &flux_input::TriggerError) {
        let Some(pane) = self.term.mux.focused_pane().map(|pane| pane.id) else {
            return;
        };
        if self.typing.folder_unknown_said.insert(pane) {
            log::warn!("nothing is offered to complete in pane {pane}: {why}");
        }
    }

    /// Insert the selected candidate into the buffer, close the menu,
    /// and stop (no auto-reopen — Tab again descends). A menu the
    /// strip's folder opened runs the line instead.
    pub(in crate::app) fn commit_autocomplete_selection(&mut self) {
        let Some((buffer, cursor)) = self.typed_line() else {
            return;
        };
        if let Some((over, replacement)) = self.typing.autocomplete.commit(&buffer, cursor)
            && let Some(editor) = self.term.input_mut()
        {
            editor.replace_range(over.start, over.end, &replacement);
        }
        self.typing.autocomplete.dismiss();
        self.overlays.popup = PopupState::Hidden;
        if std::mem::take(&mut self.typing.cd_on_pick) {
            self.submit_prompt_line();
            return;
        }
        self.update_input_display();
        self.view.request_redraw();
    }
}
