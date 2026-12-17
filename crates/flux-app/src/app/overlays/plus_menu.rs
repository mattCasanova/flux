//! The menu under the sidebar's plus. A press on the plus opens it,
//! let down from the plus's foot, wherever the plus is drawn; another
//! press on the plus, Esc, a press anywhere off the menu, a pick, or
//! a window with no plus to hang from closes it. Up and Down move
//! the selection and Enter picks; a pick runs the row's action, as
//! its chord would. What it offers is `crate::palette::PlusMenu`.

use flux_types::num;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

use super::super::{App, KeyInput};
use super::PopupState;

/// The foot of the sidebar's plus as drawn, in whole pixels: where its
/// menu hangs from. None when no plus is drawn.
pub(super) fn foot_of_plus(renderer: &flux_renderer::Renderer) -> Option<(u32, u32)> {
    let plus = renderer.sidebar_plus_rect()?;
    Some((
        num::u32_from_f32(plus.x),
        num::u32_from_f32(plus.y + plus.height),
    ))
}

impl App {
    /// Open the menu under the plus, which was just pressed. A plus
    /// that was not drawn cannot have been pressed: that is a bug,
    /// logged, and no menu opens.
    pub(in crate::app) fn open_plus_menu(&mut self) {
        if self.view.renderer.as_ref().and_then(foot_of_plus).is_none() {
            log::error!("the sidebar's plus was pressed, and no plus is drawn: no menu opens");
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.overlays.plus_menu = crate::palette::PlusMenu::default();
        self.overlays.popup = PopupState::PlusMenu;
        self.aim_rail();
        // The plus is lit while its menu is open.
        self.update_sidebar();
        self.refresh_overlay();
    }

    /// With the menu open, a left press on the plus closes it: the
    /// plus toggles its menu. Asked before the menu's own rows, so it
    /// holds where a short window has pushed the menu up over the
    /// plus. True when the press was taken; it goes no further.
    pub(super) fn plus_closes_its_menu(&mut self, button: MouseButton) -> bool {
        let at = self.mouse.last_cursor_pos;
        let taken = matches!(self.overlays.popup, PopupState::PlusMenu)
            && button == MouseButton::Left
            && self.mouse.in_window
            && self.plus_at_pixel(at.x, at.y);
        if taken {
            self.close_overlay();
        }
        taken
    }

    /// A key while the menu is open: Up and Down move the selection,
    /// stopping at both ends, and Enter picks. Every other key does
    /// nothing. (Esc and the overlays' own toggles are asked before.)
    pub(super) fn key_in_plus_menu(&mut self, event: &KeyInput) {
        match &event.logical {
            Key::Named(NamedKey::Enter) => {
                let row = self.overlays.plus_menu.selected();
                return self.pick_from_plus_menu(row, false);
            }
            Key::Named(NamedKey::ArrowDown) => self.overlays.plus_menu.step(1),
            Key::Named(NamedKey::ArrowUp) => self.overlays.plus_menu.step(-1),
            _ => return,
        }
        self.refresh_overlay();
    }

    /// Pick row `row`: the menu closes, then the row's action runs, as
    /// its chord would. A row the menu does not have is refused (the
    /// menu logs it): the menu stays as it was, and nothing runs.
    /// After a pick by the mouse the pointer is guarded: the menu has
    /// gone from under it, and the second click of a double-click must
    /// not land on what is there now.
    pub(super) fn pick_from_plus_menu(&mut self, row: usize, by_mouse: bool) {
        let Some(action) = self.overlays.plus_menu.select(row) else {
            return;
        };
        self.close_overlay();
        self.run_action(action);
        if by_mouse {
            self.guard_pointer();
            self.hover_under_pointer();
        }
    }
}
