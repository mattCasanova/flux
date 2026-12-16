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

        if !self.autocomplete.active() {
            return false;
        }

        match &event.logical {
            Key::Named(NamedKey::ArrowUp) => {
                self.autocomplete.select_prev();
                self.update_input_display();
                self.request_redraw();
                true
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.autocomplete.select_next();
                self.update_input_display();
                self.request_redraw();
                true
            }
            Key::Named(NamedKey::Tab) => {
                // Tab cycles through the open menu (Shift+Tab backwards)
                // — Warp behavior. Enter is what accepts.
                if self.modifiers.shift_key() {
                    self.autocomplete.cycle_prev();
                } else {
                    self.autocomplete.cycle_next();
                }
                self.update_input_display();
                self.request_redraw();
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
                self.autocomplete.dismiss();
                self.popup = PopupState::Hidden;
                self.update_input_display();
                self.request_redraw();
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
        if matches!(self.popup, PopupState::Autocomplete) && self.autocomplete.active() {
            let Some((buffer, cursor)) = self
                .input_ref()
                .map(|e| (e.buffer().to_string(), e.cursor()))
            else {
                return;
            };
            if !self.autocomplete.update_filter(&buffer, cursor) {
                self.popup = PopupState::Hidden;
            }
            self.update_input_display();
        }
    }

    /// Summon the autocomplete popup at the cursor (Tab in cooked
    /// mode). A single match skips the menu and completes inline.
    pub(super) fn open_autocomplete(&mut self) {
        let Some((buffer, cursor)) = self
            .input_ref()
            .map(|e| (e.buffer().to_string(), e.cursor()))
        else {
            return;
        };

        let Some(token) = Autocomplete::should_trigger(&buffer, cursor) else {
            return;
        };
        let Some(cwd) = self
            .terminal()
            .and_then(|t| t.cwd())
            .map(std::path::Path::to_path_buf)
        else {
            return;
        };
        match self.autocomplete.trigger(&cwd, &token) {
            Ok(()) if self.autocomplete.active() => {
                if self.autocomplete.visible_len() == 1 {
                    // Exactly one option — no reason to show a menu.
                    self.commit_autocomplete_selection();
                } else {
                    self.popup = PopupState::Autocomplete;
                    self.update_input_display();
                    self.request_redraw();
                }
            }
            Ok(()) => {}
            Err(e) => {
                log::warn!("autocomplete trigger failed: {e}");
            }
        }
    }

    /// Insert the selected candidate into the buffer, close the menu,
    /// and stop (no auto-reopen — Tab again descends).
    pub(in crate::app) fn commit_autocomplete_selection(&mut self) {
        let Some((buffer, cursor)) = self
            .input_ref()
            .map(|e| (e.buffer().to_string(), e.cursor()))
        else {
            return;
        };
        if let Some((replace_start, replacement)) = self.autocomplete.commit(&buffer, cursor)
            && let Some(editor) = self.input_mut()
        {
            editor.replace_range(replace_start, cursor, &replacement);
        }
        self.autocomplete.dismiss();
        self.popup = PopupState::Hidden;
        self.update_input_display();
        self.request_redraw();
    }
}
