//! Find in scrollback (F14) — Cmd+F opens a bar in the top-right,
//! typing searches as you go (literal, case-insensitive), Enter /
//! Down = next, Shift+Enter / Up = previous, Esc closes and leaves the
//! viewport where you were. Matches tint yellow, the focused one
//! orange. State is per-App (one bar), searching the focused pane.

use super::{App, PopupState};
use flux_types::FindStrip;

#[derive(Default)]
pub(crate) struct SearchBar {
    pub query: String,
}

impl App {
    pub(super) fn open_search(&mut self) {
        self.overlays.popup = PopupState::Search;
        // Reopening keeps the previous query — like every editor.
        let query = self.overlays.search.query.clone();
        if let Some(pane) = self.term.pane_mut() {
            pane.terminal.search_set(&query);
        }
        self.refresh_search_ui();
    }

    pub(super) fn close_search(&mut self) {
        self.overlays.popup = PopupState::Hidden;
        if let Some(pane) = self.term.pane_mut() {
            pane.terminal.search_clear();
        }
        if let Some(renderer) = &mut self.view.renderer {
            renderer.hide_autocomplete_popup();
        }
        self.find_drawn = None;
        self.completion_drawn = None;
        self.update_display();
        self.view.request_redraw();
    }

    /// Handle a key while the search bar is open. Always consumes the
    /// key — the bar owns the keyboard until Esc.
    pub(super) fn handle_search_key(&mut self, event: &super::KeyInput) -> bool {
        use flux_types::{Key, NamedKey};

        match &event.logical {
            Key::Named(NamedKey::Escape) => {
                self.close_search();
                return true;
            }
            Key::Named(NamedKey::Enter) => {
                if self.modifiers.shift_key() {
                    self.search_step(false);
                } else {
                    self.search_step(true);
                }
                return true;
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.search_step(true);
                return true;
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.search_step(false);
                return true;
            }
            Key::Named(NamedKey::Backspace) => {
                self.overlays.search.query.pop();
                self.apply_search_query();
                return true;
            }
            // Every other key is query text, taken below.
            Key::Named(_) | Key::Character(_) | Key::Dead(_) | Key::Unidentified => {}
        }
        // Cmd-chords (Cmd+F again, Cmd+C…) are not query text.
        if self.modifiers.super_key() || self.modifiers.control_key() {
            return true;
        }
        if let Some(text) = event.text.as_deref() {
            let printable: String = text.chars().filter(|c| !c.is_control()).collect();
            if !printable.is_empty() {
                self.overlays.search.query.push_str(&printable);
                self.apply_search_query();
            }
        }
        true
    }

    fn apply_search_query(&mut self) {
        let query = self.overlays.search.query.clone();
        if let Some(pane) = self.term.pane_mut() {
            pane.terminal.search_set(&query);
        }
        self.refresh_search_ui();
    }

    fn search_step(&mut self, forward: bool) {
        if let Some(pane) = self.term.pane_mut() {
            if forward {
                pane.terminal.search_next();
            } else {
                pane.terminal.search_prev();
            }
        }
        self.refresh_search_ui();
    }

    /// Push bar text + highlights to the renderer.
    pub(super) fn refresh_search_ui(&mut self) {
        let status = self
            .term
            .terminal()
            .and_then(flux_terminal::state::TerminalState::search_status);
        let (position, total) = status.unwrap_or((None, 0));
        let query = self.overlays.search.query.clone();
        self.find_drawn = Some(FindStrip {
            query: query.clone(),
            position,
            total,
        });
        // The find bar takes the menu's list. A later draw must not
        // put the menu back over it.
        self.completion_drawn = None;
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_search_bar(&query, position, total);
        }
        self.update_display();
        self.view.request_redraw();
    }
}
