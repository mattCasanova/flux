//! A menu hung from a thing. Each user gives its rows (pure, in
//! `crate::palette`) and its anchor; this file opens the menu, says
//! where it hangs now, takes its keys and presses, and runs a pick.
//! The users: the sidebar's plus (`plus_menu.rs`) and a block
//! (`app/block_menu.rs`).
//!
//! Up and Down move the lit row, stopping at both ends; Enter picks
//! it; Esc, a press anywhere off the menu, focus loss or an anchor
//! that is gone closes it. A left press on what opened it (its
//! *opener*) closes it too, asked before the click guard and before
//! the menu's rows, so it holds where a short window has pushed the
//! menu up over its opener. A pick closes the menu, then runs the
//! row's command; after a pick by the pointer the pointer is guarded.

use flux_renderer::OverlayPanel;
use flux_types::Button;
use flux_types::{Key, NamedKey};

use flux_terminal::state::BlockRef;

use super::super::{App, KeyInput};
use super::{PopupState, plus_menu};
use crate::palette::{Menu, MenuCommand};

/// What a menu hangs from. Asked where it is at each refresh, never
/// kept as a place. A user of the menu adds a variant, and the
/// compiler asks [`App::hangs_from`] and [`App::opener_pressed`] for
/// its arms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuAnchor {
    /// The sidebar's plus: the menu is let down from its foot, and a
    /// press on the plus closes it.
    Plus,
    /// A block's dots, on its header or on the header that sticks to
    /// the top: the menu is let down from their foot as painted now,
    /// and a press on them closes it. Neither painted: gone.
    Dots(BlockRef),
    /// The point a right press on a block was at: the menu stays
    /// there, and is gone only when its block is.
    Point { at: (u32, u32), block: BlockRef },
}

/// The menu that is open: its rows and what it hangs from.
pub(crate) struct OpenMenu {
    pub(crate) menu: Menu,
    pub(crate) anchor: MenuAnchor,
}

impl App {
    /// Open `menu`, hung from `anchor`, in place of any other popup.
    /// No menu opens over the question asked before quitting: nothing
    /// can be pressed there, so one that comes is a bug, logged.
    pub(in crate::app) fn open_menu(&mut self, menu: Menu, anchor: MenuAnchor) {
        if self.asking_to_quit() {
            log::error!(
                "a menu from {anchor:?} was to open over the question asked before quitting: it does not"
            );
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.overlays.popup = PopupState::Menu(OpenMenu { menu, anchor });
        self.aim_rail();
        // What the menu hangs from is lit while it is open.
        self.update_sidebar();
        self.refresh_overlay();
    }

    /// Where `anchor` is now, in whole pixels: the point the menu is
    /// let down from. None when it is gone.
    fn hangs_from(&self, anchor: MenuAnchor) -> Option<(u32, u32)> {
        match anchor {
            MenuAnchor::Plus => self
                .view
                .renderer
                .as_ref()
                .and_then(plus_menu::foot_of_plus),
            MenuAnchor::Dots(block) => self.foot_of_dots(block),
            MenuAnchor::Point { at, block } => self.block_is_live(block).then_some(at),
        }
    }

    /// The open menu's panel, hung from where its anchor is now. None
    /// when the anchor is gone: nothing holds the menu up.
    pub(in crate::app) fn menu_panel(&self, open: &OpenMenu) -> Option<OverlayPanel> {
        let at = self.hangs_from(open.anchor)?;
        Some(open.menu.panel(&self.prefs.keymap, at))
    }

    /// Whether this press is a left press on what opened the open
    /// menu.
    fn opener_pressed(&mut self, button: Button) -> bool {
        let PopupState::Menu(open) = &self.overlays.popup else {
            return false;
        };
        let anchor = open.anchor;
        if button != Button::Left || !self.mouse.in_window {
            return false;
        }
        let at = self.mouse.last_cursor_pos;
        match anchor {
            MenuAnchor::Plus => self.plus_at_pixel(at.x, at.y),
            MenuAnchor::Dots(block) => self.dots_at_pixel(at) == Some(block),
            MenuAnchor::Point { .. } => false,
        }
    }

    /// A press while a menu is open. On its opener (left button): the
    /// menu closes. Off the panel, any button: it closes. On the panel
    /// but no row: nothing. A left press on a row picks it, but not
    /// where the pointer is guarded. The press goes no further.
    pub(super) fn press_on_menu(&mut self, button: Button) {
        if self.opener_pressed(button) {
            return self.close_overlay();
        }
        if let Some(row) = self.row_to_pick(button) {
            self.pick_from_menu(row, true);
        }
    }

    /// A key while a menu is open: Up and Down move the lit row,
    /// stopping at both ends, and Enter picks. Every other key does
    /// nothing. (Esc and the overlays' own toggles are asked before.)
    pub(super) fn key_in_menu(&mut self, event: &KeyInput) {
        let PopupState::Menu(open) = &mut self.overlays.popup else {
            log::error!("a key was handed to the menu, and no menu is open");
            return;
        };
        match &event.logical {
            Key::Named(NamedKey::Enter) => {
                let row = open.menu.selected();
                return self.pick_from_menu(row, false);
            }
            Key::Named(NamedKey::ArrowDown) => open.menu.step(1),
            Key::Named(NamedKey::ArrowUp) => open.menu.step(-1),
            // Every other key does nothing. Esc is asked before this.
            Key::Named(_) | Key::Character(_) | Key::Dead(_) | Key::Unidentified => return,
        }
        self.refresh_overlay();
    }

    /// Pick row `row`: the menu closes, then the row's command runs. A
    /// row the menu does not have is refused (the menu logs it): the
    /// menu stays as it was, and nothing runs. After a pick by the
    /// mouse the pointer is guarded: the menu has gone from under it,
    /// and the second click of a double-click must not land on what is
    /// there now.
    fn pick_from_menu(&mut self, row: usize, by_mouse: bool) {
        let PopupState::Menu(open) = &mut self.overlays.popup else {
            log::error!("row {row} of a menu was picked, and no menu is open");
            return;
        };
        let Some(command) = open.menu.select(row) else {
            return;
        };
        self.close_overlay();
        self.run_menu_command(command);
        if by_mouse {
            self.guard_pointer();
            self.hover_under_pointer();
            self.correct_block_hover();
        }
    }

    /// Do what a menu's row says. The one place a `MenuCommand` is
    /// acted on, as `run_action` is for an `Action`.
    fn run_menu_command(&mut self, command: MenuCommand) {
        match command {
            MenuCommand::Do(action) => {
                self.run_action(action);
            }
            MenuCommand::Block(command, block) => self.run_block_command(command, block),
        }
    }
}
