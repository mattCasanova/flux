//! Keyboard event routing.
//!
//! `handle_keyboard` is the top-level entry point. Order of operations:
//!
//! 1. Drop key releases (only Pressed events do anything).
//! 2. **Global actions** from the keymap (tabs, find) — they must work
//!    while a popup or vim owns the keyboard.
//! 3. **Popup intercept** — autocomplete / search bar get the key.
//! 4. Remaining keymap actions (clipboard everywhere; scroll / undo /
//!    block hops only when the editor owns the keyboard).
//! 5. Branch to `handle_keyboard_raw` (PTY-first) or
//!    `handle_keyboard_cooked` (editor-first).
//!
//! Chords live in `crate::keys` (defaults + `[keys]` overrides); this
//! file only decides *when* an action may fire and what it does.

mod autocomplete;
mod prompt;

use super::{App, KeyInput, PopupState};
use crate::keys::Action;

/// How close together a key and a menu pick of the same action count
/// as one press delivered twice. Far shorter than key repeat.
const SAME_PRESS: std::time::Duration = std::time::Duration::from_millis(30);

/// `last` is `action`, run within [`SAME_PRESS`] before `now`.
fn just_ran(
    last: Option<(Action, std::time::Instant)>,
    action: Action,
    now: std::time::Instant,
) -> bool {
    last.is_some_and(|(ran, at)| ran == action && now.saturating_duration_since(at) < SAME_PRESS)
}

/// A key that only changes what other keys mean.
const fn is_modifier(named: winit::keyboard::NamedKey) -> bool {
    use winit::keyboard::NamedKey;
    matches!(
        named,
        NamedKey::Shift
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
    )
}

impl App {
    pub(crate) fn handle_keyboard(&mut self, event: &KeyInput) {
        self.wake_cursor();
        let action = self
            .keymap
            .action_for(&event.logical, &event.unmodified, self.modifiers);
        if let Some(action) = action {
            let now = std::time::Instant::now();
            if just_ran(self.last_menu_action, action, now) {
                // The menu bar has just run this chord's action.
                return;
            }
            self.last_key_action = Some((action, now));
        }
        self.route_key(event, action);
    }

    /// Send a key press, and the action its chord is bound to, where
    /// they belong. Order of operations in the module docs.
    fn route_key(&mut self, event: &KeyInput, action: Option<Action>) {
        // A modal overlay sees every key first, global shortcuts
        // included — nothing may happen behind it.
        if self.overlay_open() {
            self.handle_overlay_key(event, action);
            return;
        }

        // The settings page takes the keyboard from the panes under
        // it: global chords still run, everything else is the page's.
        if self.settings_shown() {
            match action {
                Some(action) if action.is_global() => {
                    self.run_action(action);
                }
                _ => self.handle_settings_key(event),
            }
            return;
        }

        if let Some(action) = action
            && action.is_global()
            && self.run_action(action)
        {
            return;
        }

        // Popup intercept — exhaustive match, no wildcard.
        match &self.popup {
            PopupState::Hidden => {}
            PopupState::Shortcuts | PopupState::Palette | PopupState::Themes => {
                // Modal overlays return before the popup intercept.
                // Nothing may happen behind one, so the key is dropped.
                log::error!("a key reached the popup intercept with a modal overlay open");
                return;
            }
            PopupState::Autocomplete => {
                if self.handle_autocomplete_key(event) {
                    return;
                }
            }
            PopupState::Search => {
                if self.handle_search_key(event) {
                    return;
                }
            }
        }

        let pty_owns = self.pty_owns_keyboard();
        // An action ends a search of the history first, the command
        // stood on left in the box: a paste then goes into that
        // command, and an undo undoes the search.
        if action.is_some() && !pty_owns && self.searching_history() {
            self.edit_input(false, |editor| {
                editor.search_keep();
            });
        }
        if let Some(action) = action
            && (!pty_owns || action.allowed_in_raw())
            && self.run_action(action)
        {
            return;
        }

        if pty_owns {
            self.handle_keyboard_raw(event);
            return;
        }

        self.handle_keyboard_cooked(event);
    }

    /// Run what was picked in the menu bar since the last look.
    pub(crate) fn run_menu_picks(&mut self) {
        let picked: Vec<Action> = match &self.menu_actions {
            Some(actions) => actions.try_iter().collect(),
            None => return,
        };
        for action in picked {
            self.run_menu_action(action, std::time::Instant::now());
        }
    }

    /// A menu item was picked, by the mouse or by its key.
    pub(crate) fn run_menu_action(&mut self, action: Action, now: std::time::Instant) {
        if just_ran(self.last_key_action, action, now) {
            // The key has just run it: the system delivered both.
            return;
        }
        self.last_menu_action = Some((action, now));

        if let Some(chord) = self.keymap.chord_for(action).cloned() {
            // The item has a key: do exactly what pressing it would,
            // here and now — swallowed by an open overlay, handed on
            // to the prompt or the program when the action declines.
            // (When the system takes a chord for the menu, this is
            // the only way that press reaches Flux at all.)
            let held = std::mem::replace(&mut self.modifiers, chord.modifiers());
            self.route_key(&KeyInput::from_chord(&chord), Some(action));
            self.modifiers = held;
        } else {
            // No key to stand in for: the same rules, applied here.
            if self.overlay_open() {
                self.close_overlay();
            }
            // Editing and scrolling belong to the prompt; while a
            // program has the keyboard they are its business.
            if !self.pty_owns_keyboard() || action.allowed_in_raw() {
                self.run_action(action);
            }
        }
        self.request_redraw();
    }

    /// Perform a keymap action. Returns false when the action declined
    /// the key (Copy with nothing selected) so it falls through.
    pub(super) fn run_action(&mut self, action: Action) -> bool {
        // With the settings page in front there is no pane and no
        // prompt: what acts on those does nothing, however it was
        // asked for (key, palette or menu).
        if self.settings_shown()
            && matches!(
                super::settings::on_settings(action),
                super::settings::OnSettings::HasNothingToActOn
            )
        {
            return true;
        }
        match action {
            Action::NewTab => self.new_tab(),
            Action::CloseTab => self.close_current_tab(),
            Action::NextTab => self.cycle_tab(1),
            Action::PrevTab => self.cycle_tab(-1),
            Action::Tab1
            | Action::Tab2
            | Action::Tab3
            | Action::Tab4
            | Action::Tab5
            | Action::Tab6
            | Action::Tab7
            | Action::Tab8
            | Action::Tab9 => self.go_to_tab(action),
            Action::Find => self.toggle_search(),
            Action::Copy => return self.handle_copy(),
            Action::CopyBlockOutput => return self.copy_last_block_output(),
            Action::Paste => self.handle_paste(),
            Action::Undo | Action::Redo => self.undo_or_redo(action),
            Action::ScrollLineUp => self.scroll_terminal(1),
            Action::ScrollLineDown => self.scroll_terminal(-1),
            Action::ScrollPageUp => self.scroll_page(true),
            Action::ScrollPageDown => self.scroll_page(false),
            Action::PrevBlock => self.step_block_selection(-1),
            Action::NextBlock => self.step_block_selection(1),
            Action::SplitRight => self.split_focused(crate::mux::SplitAxis::Horizontal),
            Action::SplitDown => self.split_focused(crate::mux::SplitAxis::Vertical),
            Action::ClosePane => self.close_focused_pane(),
            Action::ZoomPane => self.toggle_pane_zoom(),
            Action::FocusPaneLeft => return self.focus_pane_direction(-1, 0),
            Action::FocusPaneRight => return self.focus_pane_direction(1, 0),
            Action::FocusPaneUp => return self.focus_pane_direction(0, -1),
            Action::FocusPaneDown => return self.focus_pane_direction(0, 1),
            Action::ToggleSidebar => self.toggle_sidebar(),
            Action::SidebarRail => self.toggle_sidebar_rail(),
            Action::CommandPalette => self.toggle_palette(),
            Action::ShowShortcuts => self.toggle_shortcuts(),
            Action::FontBigger => self.step_font_size(1),
            Action::FontSmaller => self.step_font_size(-1),
            Action::FontReset => self.set_font_size(self.config.font.size),
            Action::OpenSettings => self.open_settings(),
            Action::OpenConfig => self.open_config_file(),
            Action::PickTheme => self.toggle_theme_picker(),
        }
        true
    }

    /// Switch to the tab a go-to-tab action names.
    fn go_to_tab(&mut self, action: Action) {
        if let Some(index) = action.tab_index() {
            self.select_tab(index);
        } else {
            log::error!("{action:?} is a go-to-tab action and names no tab");
        }
    }

    /// Open the find bar, or close it if it is open.
    fn toggle_search(&mut self) {
        if matches!(self.popup, PopupState::Search) {
            self.close_search();
        } else {
            self.open_search();
        }
    }

    /// Undo the last edit to the command line, or (for
    /// `Action::Redo`) put it back.
    fn undo_or_redo(&mut self, action: Action) {
        if action == Action::Undo {
            if let Some(editor) = self.input_mut() {
                editor.undo();
            }
        } else if let Some(editor) = self.input_mut() {
            editor.redo();
        }
        self.maybe_update_autocomplete();
        self.update_input_display();
        self.request_redraw();
    }

    /// True when keystrokes belong to the PTY rather than the Flux
    /// editor: alt-screen programs (vim, Claude Code), and any command
    /// still executing per OSC 133 phase (sudo password prompts, REPLs,
    /// and interactive programs that never touch the alt screen). At the
    /// shell prompt — integration phase Prompt/Input, or no integration
    /// at all — the Flux editor owns the keyboard.
    pub(super) fn pty_owns_keyboard(&self) -> bool {
        self.raw_mode()
            || self
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::is_executing)
    }

    /// Raw-mode key handling — the PTY owns the keyboard.
    fn handle_keyboard_raw(&mut self, event: &KeyInput) {
        use winit::keyboard::Key;

        // Typing returns a scrolled viewport to the live tail, same as
        // submitting does in cooked mode. No-op on the alt screen where
        // the offset is always 0.
        self.snap_to_bottom();

        // What the program has asked of the keyboard: arrows in
        // their application form (vim, less), and the newer way of
        // saying keys that tells Shift+Enter from Enter.
        let asked = self
            .terminal()
            .map(flux_terminal::state::TerminalState::keyboard_asked)
            .unwrap_or_default();
        let asked = crate::key_bytes::Asked {
            app_cursor: asked.app_cursor,
            tell_apart: asked.tell_apart,
            all_keys: asked.all_keys,
            with_text: asked.with_text,
        };
        // A Cmd chord is Flux's own: nothing of it leaks into vim,
        // Claude or the running command.
        // (Cmd+Backspace alone goes through, as it always has.)
        if self.modifiers.super_key()
            && event.logical != Key::Named(winit::keyboard::NamedKey::Backspace)
        {
            self.request_redraw();
            return;
        }
        let bytes = crate::key_bytes::bytes(
            &event.logical,
            &event.unmodified,
            event.text.as_deref(),
            self.modifiers,
            asked,
        );
        if let Some(bytes) = bytes
            && let Some(pane) = self.pane_mut()
        {
            pane.send(&bytes);
        }

        self.request_redraw();
    }
}
