//! Keyboard event routing.
//!
//! `handle_keyboard` is the top-level entry point. Order of operations:
//!
//! 1. Drop key releases (only Pressed events do anything), and the
//!    repeats of a key spent closing a name field (`key_is_spent`).
//! 2. **What is in front of the panes** takes the key first:
//!    quitting, a modal overlay, a name being typed in the sidebar,
//!    the settings page, a surface with the focus
//!    (`key_taken_in_front`).
//! 3. **Global actions** from the keymap (tabs, find) — they must work
//!    while a popup or vim owns the keyboard.
//! 4. **Popup intercept** — autocomplete / search bar get the key.
//! 5. Remaining keymap actions (clipboard everywhere; scroll / undo /
//!    block hops only when the editor owns the keyboard).
//! 6. Branch to `handle_keyboard_raw` (PTY-first) or
//!    `handle_keyboard_cooked` (editor-first).
//!
//! Chords live in `crate::keys` (defaults + `[keys]` overrides); this
//! file only decides *when* an action may fire and what it does.

mod autocomplete;
mod prompt;

pub(in crate::app) use autocomplete::Summoned;

use super::{App, KeyInput, PopupState};
use crate::cards::ColumnKey;
use crate::keys::{Action, Area, blocks, edit, groups, panes, scroll, tabs, view};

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
        if self.key_is_spent(event) {
            return;
        }
        self.wake_cursor();
        let action =
            self.prefs
                .keymap
                .action_for(&event.logical, &event.unmodified, self.modifiers);
        if let Some(action) = action
            && !self.menu.key_may_run(action, self.now())
        {
            // The menu bar has just run this chord's action.
            return;
        }
        self.route_key(event, action);
    }

    /// Send a key press, and the action its chord is bound to, where
    /// they belong. Order of operations in the module docs.
    fn route_key(&mut self, event: &KeyInput, action: Option<Action>) {
        if self.key_taken_in_front(event, action) {
            return;
        }

        if let Some(action) = action
            && action.is_global()
            && self.run_action(action)
        {
            return;
        }

        // Popup intercept — exhaustive match, no wildcard.
        match &self.overlays.popup {
            PopupState::Hidden => {}
            PopupState::Shortcuts
            | PopupState::Palette
            | PopupState::Menu(_)
            | PopupState::Themes => {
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

        let pty_owns = self.term.pty_owns_keyboard();
        // A key that comes during a search of the history and that the
        // search does not take ends it: here if it is an action, in
        // `handle_keyboard_cooked` if not.
        let in_search = !pty_owns && self.term.searching_history();
        // An action ends it first, the command stood on left in the
        // box: a paste then goes into that command, and an undo undoes
        // the search.
        if action.is_some() && in_search {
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

        self.handle_keyboard_cooked(event, in_search);
    }

    /// A key that what is in front of the panes takes, whatever it is:
    /// quitting's, a modal overlay's, a name being typed, the settings
    /// page's. True when it was taken.
    fn key_taken_in_front(&mut self, event: &KeyInput, action: Option<Action>) -> bool {
        // Quitting comes first: its action runs from under anything,
        // and its question takes every key while it is up.
        if self.quit_takes(Some(event), action) {
            return true;
        }
        // A modal overlay sees every key first, global shortcuts
        // included — nothing may happen behind it.
        if self.overlays.modal_open() {
            self.handle_overlay_key(event, action);
            return true;
        }
        // A name being typed in the sidebar has every key, before the
        // settings page and the global chords.
        if self.sidebar.is_naming() {
            self.key_in_name_field(event, action);
            return true;
        }
        // The settings page takes the keyboard from the panes under
        // it: global chords still run, everything else is the page's,
        // and so is a global chord that declined (a group key with
        // nowhere to go), as it was before that chord was bound.
        if self.term.settings_shown() {
            let taken = action.is_some_and(|action| action.is_global() && self.run_action(action));
            if !taken {
                self.handle_settings_key(event);
            }
            return true;
        }
        // A surface with the focus has every key: its action runs (the
        // gate in `run_action` drops what has nothing to act on), a key
        // that is no action goes to the column, and nothing, a declined
        // action included, reaches a shell. The helpers answer none
        // then; this guards against a later change that points them at
        // a shell.
        if let Some(id) = self.surface_in_focus() {
            match action {
                Some(action) => {
                    self.run_action(action);
                }
                None => self.key_on_column(id, &event.logical),
            }
            return true;
        }
        false
    }

    /// Run what was picked in the menu bar since the last look.
    pub(crate) fn run_menu_picks(&mut self) {
        for action in self.menu.picked() {
            self.run_menu_action(action, self.now());
        }
    }

    /// A menu item was picked, by the mouse or by its key.
    pub(crate) fn run_menu_action(&mut self, action: Action, now: std::time::Instant) {
        if !self.menu.menu_may_run(action, now) {
            // The key has just run it: the system delivered both.
            return;
        }

        if let Some(chord) = self.prefs.keymap.chord_for(action).cloned() {
            // The item has a key: do exactly what pressing it would,
            // here and now — swallowed by an open overlay, handed on
            // to the prompt or the program when the action declines.
            // (When the system takes a chord for the menu, this is
            // the only way that press reaches Flux at all.)
            let held = std::mem::replace(&mut self.modifiers, chord.modifiers());
            let refused = self.menu_row_refused(action);
            self.route_key(&KeyInput::from_chord(&chord), Some(action));
            self.modifiers = held;
            if refused {
                self.say_why_the_box_is_not_filled();
            }
        } else if !self.quit_takes(None, Some(action)) {
            // No key to stand in for: the same rules, applied here.
            if self.overlays.modal_open() {
                self.close_overlay();
            }
            // Editing and scrolling belong to the prompt; while a
            // program has the keyboard they are its business.
            if !self.term.pty_owns_keyboard() || action.allowed_in_raw() {
                self.run_action(action);
            } else if self.menu_row_refused(action) {
                self.say_why_the_box_is_not_filled();
            }
        }
        self.view.request_redraw();
    }

    /// Whether the menu row of `action` does nothing because a program
    /// has the keys, nothing is in front of the panes, and the action
    /// says so then. The row replays the action's key, which is the
    /// program's: the row must say why it did nothing.
    fn menu_row_refused(&self, action: Action) -> bool {
        action.says_when_a_program_has_the_keys()
            && !action.allowed_in_raw()
            && self.term.pty_owns_keyboard()
            && !self.overlays.modal_open()
            && !self.sidebar.is_naming()
            && !self.term.settings_shown()
    }

    /// Perform a keymap action. Returns false when the action declined
    /// the key (Copy with nothing selected) so it falls through.
    ///
    /// Each category of actions is run by a function of its own,
    /// handed the action as its category's own: the compiler asks
    /// that function, and no other, for an arm for a new action.
    pub(super) fn run_action(&mut self, action: Action) -> bool {
        // While a name is being typed no action runs, however it was
        // asked for, but a paste into it and Quit: the one door for
        // those that come with no key.
        if self.sidebar.is_naming() && self.action_while_naming(action) {
            return true;
        }
        // With the settings page in front there is no pane and no
        // prompt: what acts on those does nothing, however it was
        // asked for (key, palette or menu).
        if self.term.settings_shown()
            && matches!(
                super::settings::on_settings(action),
                super::settings::OnSettings::HasNothingToActOn
            )
        {
            return true;
        }
        // With a surface in focus, the same for what acts on a shell.
        if self.surface_in_focus().is_some()
            && matches!(
                super::surface::on_surface(action),
                super::surface::OnSurface::HasNothingToActOn
            )
        {
            return true;
        }
        match action.area() {
            Area::Tabs(action) => self.run_tab_action(action),
            Area::Groups(action) => self.run_group_action(action),
            Area::Panes(action) => self.run_pane_action(action),
            Area::Blocks(action) => self.run_block_action(action),
            Area::Edit(action) => self.run_edit_action(action),
            Area::Scroll(action) => self.run_scroll_action(action),
            Area::View(action) => self.run_view_action(action),
        }
    }

    /// Run an action of the Tabs category. It never declines.
    fn run_tab_action(&mut self, action: tabs::Action) -> bool {
        match action {
            tabs::Action::NewTab => self.new_tab(),
            tabs::Action::CloseTab => self.close_current_tab(),
            tabs::Action::NextTab => self.cycle_tab(1),
            tabs::Action::PrevTab => self.cycle_tab(-1),
            tabs::Action::RenameTab => self.rename_tab(),
        }
        true
    }

    /// Run an action of the Groups category. The step to the next or
    /// previous group declines with one group: the key is not ours,
    /// and goes on as it did before it was bound (as moving the focus
    /// does with one pane). A move up or down declines only with a
    /// page in front; with nowhere to go it still takes the key, as
    /// the block steps do. A digit and a new group never decline.
    fn run_group_action(&mut self, action: groups::Action) -> bool {
        match action {
            groups::Action::NewGroup => self.new_group(),
            groups::Action::NextGroup => return self.cycle_group(1),
            groups::Action::PrevGroup => return self.cycle_group(-1),
            groups::Action::MoveTabUp => return self.move_tab(-1),
            groups::Action::MoveTabDown => return self.move_tab(1),
            groups::Action::RenameGroup => self.rename_group(),
            groups::Action::Group1
            | groups::Action::Group2
            | groups::Action::Group3
            | groups::Action::Group4
            | groups::Action::Group5
            | groups::Action::Group6
            | groups::Action::Group7
            | groups::Action::Group8
            | groups::Action::Group9 => self.go_to_group(action.into()),
        }
        true
    }

    /// Run an action of the Panes category. Moving the focus declines
    /// when the tab has one pane.
    fn run_pane_action(&mut self, action: panes::Action) -> bool {
        match action {
            panes::Action::SplitRight => self.split_focused(crate::mux::SplitAxis::Horizontal),
            panes::Action::SplitDown => self.split_focused(crate::mux::SplitAxis::Vertical),
            panes::Action::ClosePane => self.close_focused_pane(),
            panes::Action::ZoomPane => self.toggle_pane_zoom(),
            panes::Action::FocusPaneLeft => return self.focus_pane_direction(-1, 0),
            panes::Action::FocusPaneRight => return self.focus_pane_direction(1, 0),
            panes::Action::FocusPaneUp => return self.focus_pane_direction(0, -1),
            panes::Action::FocusPaneDown => return self.focus_pane_direction(0, 1),
        }
        true
    }

    /// Run an action of the Blocks category. Copying the last block's
    /// output declines when there is none. Clearing the pane takes
    /// the key even when the pane is not cleared, as the block steps
    /// do with no block to step to, and as re-running a block does
    /// with no line to put back: on Linux their chords fall through
    /// to the prompt as Ctrl+K and Ctrl+R, bytes for the shell and
    /// the box.
    fn run_block_action(&mut self, action: blocks::Action) -> bool {
        match action {
            blocks::Action::PrevBlock => self.step_block_selection(-1),
            blocks::Action::NextBlock => self.step_block_selection(1),
            blocks::Action::CopyBlockOutput => return self.copy_last_block_output(),
            blocks::Action::ClearPane => self.clear_pane(),
            blocks::Action::RerunBlock => self.rerun_block(),
        }
        true
    }

    /// Run an action of the Edit category. Copy declines with nothing
    /// selected.
    fn run_edit_action(&mut self, action: edit::Action) -> bool {
        match action {
            edit::Action::Copy => return self.handle_copy(),
            edit::Action::Paste => self.handle_paste(),
            edit::Action::Undo | edit::Action::Redo => self.undo_or_redo(action.into()),
            edit::Action::Find => self.toggle_search(),
        }
        true
    }

    /// Run an action of the Scroll category. It never declines.
    fn run_scroll_action(&mut self, action: scroll::Action) -> bool {
        // With a surface in focus the surface scrolls, and no shell.
        if let Some(id) = self.surface_in_focus() {
            let key = match action {
                scroll::Action::ScrollLineUp => ColumnKey::LineUp,
                scroll::Action::ScrollLineDown => ColumnKey::LineDown,
                scroll::Action::ScrollPageUp => ColumnKey::PageUp,
                scroll::Action::ScrollPageDown => ColumnKey::PageDown,
            };
            self.key_column(id, key);
            return true;
        }
        match action {
            scroll::Action::ScrollLineUp => self.scroll_terminal(1),
            scroll::Action::ScrollLineDown => self.scroll_terminal(-1),
            scroll::Action::ScrollPageUp => self.scroll_page(true),
            scroll::Action::ScrollPageDown => self.scroll_page(false),
        }
        true
    }

    /// Run an action of the View category. It never declines.
    fn run_view_action(&mut self, action: view::Action) -> bool {
        match action {
            view::Action::ToggleSidebar => self.toggle_sidebar(),
            view::Action::SidebarRail => self.toggle_sidebar_rail(),
            view::Action::ShowChanges => self.show_changes(),
            view::Action::CommandPalette => self.toggle_palette(),
            view::Action::ShowShortcuts => self.toggle_shortcuts(),
            view::Action::FontBigger => self.step_font_size(1),
            view::Action::FontSmaller => self.step_font_size(-1),
            view::Action::FontReset => self.set_font_size(self.prefs.config.font.size),
            view::Action::OpenSettings => self.open_settings(),
            view::Action::OpenConfig => self.open_config_file(),
            view::Action::PickTheme => self.toggle_theme_picker(),
            view::Action::Quit => self.request_quit(),
        }
        true
    }

    /// Go where the digit key of a go-to-group action goes now: with
    /// one group, a tab.
    fn go_to_group(&mut self, action: Action) {
        if let Some(n) = action.group_index() {
            self.go_to_digit(n);
        } else {
            log::error!("{action:?} is a go-to-group action and names no digit");
        }
    }

    /// Open the find bar, or close it if it is open.
    fn toggle_search(&mut self) {
        if matches!(self.overlays.popup, PopupState::Search) {
            self.close_search();
        } else {
            self.open_search();
        }
    }

    /// Undo the last edit to the command line, or (for
    /// `Action::Redo`) put it back.
    fn undo_or_redo(&mut self, action: Action) {
        if action == Action::Undo {
            if let Some(editor) = self.term.input_mut() {
                editor.undo();
            }
        } else if let Some(editor) = self.term.input_mut() {
            editor.redo();
        }
        self.maybe_update_autocomplete();
        self.update_input_display();
        self.view.request_redraw();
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
            .term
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
            self.view.request_redraw();
            return;
        }
        let bytes = crate::key_bytes::bytes(
            &event.logical,
            &event.unmodified,
            event.text.as_deref(),
            self.modifiers,
            asked,
        );
        let now = self.now();
        if let Some(bytes) = bytes
            && let Some(pane) = self.term.pane_mut()
        {
            pane.send(&bytes, now);
        }

        self.view.request_redraw();
    }
}
