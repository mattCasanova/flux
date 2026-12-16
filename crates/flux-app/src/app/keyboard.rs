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

use flux_input::Autocomplete;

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

    /// Handle a key while the autocomplete popup is active. Returns
    /// `true` if the key was consumed (caller should not process it
    /// further).
    fn handle_autocomplete_key(&mut self, event: &KeyInput) -> bool {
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

    /// Cooked-mode key handling — keystrokes go through the Flux input editor,
    /// Enter submits the composed line, `Ctrl+<letter>` bypasses the editor.
    fn handle_keyboard_cooked(&mut self, event: &KeyInput) {
        use winit::keyboard::{Key, NamedKey};

        // A search of the history has the keys first.
        if self.searching_history() && self.key_in_history_search(event) {
            return;
        }
        // Ctrl+R starts one. It takes the keys, so a completion menu
        // that is up goes.
        if event.text.as_deref() == Some("\x12") && !self.modifiers.super_key() {
            if matches!(self.popup, PopupState::Autocomplete) {
                self.dismiss_popup();
            }
            self.take_in_shell_history();
            self.edit_input(false, flux_input::InputEditor::search_start);
            return;
        }

        let Key::Named(named) = &event.logical else {
            return self.type_at_prompt(event.text.as_deref());
        };
        match named {
            NamedKey::Enter => self.enter_at_prompt(),
            // Tab summons the autocomplete popup (when it's open, the
            // popup intercept handles Tab as "commit"). Always
            // swallowed in cooked mode — sending \t to the shell would
            // trigger the shell's own completion under our editor.
            NamedKey::Tab => self.open_autocomplete(),
            NamedKey::Backspace => self.edit_input(true, |editor| {
                editor.backspace();
            }),
            NamedKey::Delete => self.edit_input(true, |editor| {
                editor.delete_forward();
            }),
            NamedKey::ArrowLeft => self.edit_input(false, |editor| {
                editor.move_left();
            }),
            NamedKey::ArrowRight => self.edit_input(false, |editor| {
                editor.move_right();
            }),
            NamedKey::Home => self.edit_input(false, |editor| {
                editor.home_line();
            }),
            NamedKey::End => self.edit_input(false, |editor| {
                editor.end_line();
            }),
            NamedKey::ArrowUp => self.arrow_up_at_prompt(),
            NamedKey::ArrowDown => self.arrow_down_at_prompt(),
            NamedKey::Escape => {
                if !self.escape_at_prompt() {
                    // Nothing to dismiss: the key's text (ESC) goes on
                    // to the shell like any other control byte.
                    self.type_at_prompt(event.text.as_deref());
                }
            }
            _ => self.type_at_prompt(event.text.as_deref()),
        }
    }

    /// Apply one edit to the focused pane's input box and redraw it.
    /// `refilter` re-filters an open completion menu — for edits that
    /// change the text, not ones that only move the cursor.
    fn edit_input(&mut self, refilter: bool, edit: impl FnOnce(&mut flux_input::InputEditor)) {
        if let Some(editor) = self.input_mut() {
            edit(editor);
        }
        self.update_input_display();
        if refilter {
            self.maybe_update_autocomplete();
        }
        self.request_redraw();
    }

    /// Enter at the prompt: Shift+Enter adds a line, Enter submits.
    fn enter_at_prompt(&mut self) {
        if self.modifiers.shift_key() {
            return self.edit_input(false, |editor| {
                editor.insert_newline();
            });
        }
        // Submitting a command returns the viewport to the live tail —
        // standard "typing brings you back".
        self.snap_to_bottom();
        self.clear_selection();
        // The command's own block is what matters next: one picked
        // out before is let go, and with it the arrows.
        if let Some(pane) = self.pane_mut()
            && pane.terminal.has_block_selection()
        {
            pane.terminal.clear_block_selection();
            self.update_display();
        }
        let line = self
            .input_mut()
            .map(flux_input::InputEditor::take_line)
            .unwrap_or_default();
        // Empty Enter at an integrated prompt is a no-op (Warp
        // behavior) — sending \r would mint a bare header-only block
        // for nothing.
        let nothing_to_run = line.is_empty()
            && self
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::integration_active);
        if !nothing_to_run && let Some(pane) = self.pane_mut() {
            pane.submit(&line);
        }
        self.update_input_display();
        self.request_redraw();
    }

    fn searching_history(&self) -> bool {
        self.input_ref().is_some_and(|e| e.search_query().is_some())
    }

    /// Read the shell's history file if it has changed, for what
    /// other terminals have run since it was last read. Done as a
    /// walk back through history starts, never during one: the
    /// commands are added at the end, under where the walk begins.
    fn take_in_shell_history(&mut self) {
        if self
            .input_ref()
            .is_some_and(flux_input::InputEditor::is_in_history_recall)
        {
            return;
        }
        if let Some(file) = &mut self.shell_history
            && let Some(ran) = file.read_if_changed()
        {
            let added = self.base_history.take_in(ran);
            log::debug!("{added} new commands from the shell's history");
        }
    }

    /// A key pressed while the history is being searched. Typing
    /// narrows the search, the arrows (and Ctrl+R again) move through
    /// what matches, Esc gives it up. True if the search took the
    /// key; any other key ends the search with the command stood on
    /// left in the box, and is then handled as usual — so Enter runs
    /// it, and Left starts editing it.
    fn key_in_history_search(&mut self, event: &KeyInput) -> bool {
        use winit::keyboard::{Key, NamedKey};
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
    /// (Up with a leader is a keymap action and never gets here.)
    fn arrow_up_at_prompt(&mut self) {
        if self.arrow_moves_block_selection(-1) {
            return;
        }
        let on_first_line = self.input_ref().is_none_or(|e| e.cursor_line() == 0);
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
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_block_selection)
            || self.input_ref().is_some_and(|e| !e.buffer().is_empty())
        {
            return false;
        }
        let moved = self
            .pane_mut()
            .is_some_and(|pane| pane.terminal.select_block_step(step));
        if !moved
            && step > 0
            && let Some(pane) = self.pane_mut()
        {
            pane.terminal.clear_block_selection();
        }
        self.update_display();
        self.request_redraw();
        true
    }

    /// Escape dismisses one thing, in this order: a history recall, a
    /// text selection, a block highlight. False when there was
    /// nothing to dismiss.
    fn escape_at_prompt(&mut self) -> bool {
        if self
            .input_ref()
            .is_some_and(flux_input::InputEditor::is_in_history_recall)
        {
            self.edit_input(false, |editor| {
                editor.cancel_history_recall();
            });
            return true;
        }
        if self
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_selection)
        {
            self.clear_selection();
            return true;
        }
        if self
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_block_selection)
        {
            if let Some(pane) = self.pane_mut() {
                pane.terminal.clear_block_selection();
            }
            self.update_display();
            self.request_redraw();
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
                if let Some(editor) = self.input_mut() {
                    editor.clear();
                }
                self.update_input_display();
            }
            if let Some(pane) = self.pane_mut() {
                pane.send(text.as_bytes());
            }
        } else {
            // Typing means the user has moved on — stale selections go,
            // and with the block selection the arrows come back to
            // the input box.
            self.clear_selection();
            if let Some(pane) = self.pane_mut()
                && pane.terminal.has_block_selection()
            {
                pane.terminal.clear_block_selection();
                self.update_display();
            }
            if let Some(editor) = self.input_mut() {
                editor.insert_str(text);
            }
            self.update_input_display();
            self.maybe_update_autocomplete();
        }

        self.request_redraw();
    }

    /// Re-filter the popup after an edit — only when it's already open.
    /// The popup never opens itself; Tab summons it (Warp model: typing
    /// is quiet, Enter always submits, completion is explicit).
    pub(super) fn maybe_update_autocomplete(&mut self) {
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
    fn open_autocomplete(&mut self) {
        let Some((buffer, cursor)) = self
            .input_ref()
            .map(|e| (e.buffer().to_string(), e.cursor()))
        else {
            return;
        };

        let Some((token_start, command)) = Autocomplete::should_trigger(&buffer, cursor) else {
            return;
        };
        let Some(cwd) = self
            .terminal()
            .and_then(|t| t.cwd())
            .map(std::path::Path::to_path_buf)
        else {
            return;
        };
        match self
            .autocomplete
            .trigger(&cwd, &buffer, cursor, token_start, &command)
        {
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
    pub(super) fn commit_autocomplete_selection(&mut self) {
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
