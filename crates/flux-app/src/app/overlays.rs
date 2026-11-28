//! The two modal overlays: the shortcut cheat sheet and the command
//! palette. Content comes from `crate::palette` (pure); this file
//! opens and closes them and routes keys while one is up.
//!
//! Both are modal: while one is open it sees every key first — global
//! shortcuts included — so nothing happens behind it.

use super::{App, PopupState};
use crate::keys::Action;

impl App {
    /// Close whatever overlay or popup is up so a new one can open.
    fn dismiss_popup(&mut self) {
        match self.popup {
            PopupState::Hidden => {}
            PopupState::Search => self.close_search(),
            PopupState::Autocomplete => {
                self.autocomplete.dismiss();
                self.popup = PopupState::Hidden;
                if let Some(renderer) = &mut self.renderer {
                    renderer.hide_autocomplete_popup();
                }
            }
            PopupState::Shortcuts | PopupState::Palette => self.close_overlay(),
        }
    }

    pub(super) fn toggle_shortcuts(&mut self) {
        if matches!(self.popup, PopupState::Shortcuts) {
            self.close_overlay();
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.popup = PopupState::Shortcuts;
        self.refresh_overlay();
    }

    pub(super) fn toggle_palette(&mut self) {
        if matches!(self.popup, PopupState::Palette) {
            self.close_overlay();
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.scroll_accum = 0.0;
        self.palette = crate::palette::Palette {
            pty_owns_keyboard: self.pty_owns_keyboard(),
            ..Default::default()
        };
        self.popup = PopupState::Palette;
        self.refresh_overlay();
    }

    /// True while the cheat sheet or the palette is up.
    pub(super) fn overlay_open(&self) -> bool {
        matches!(self.popup, PopupState::Shortcuts | PopupState::Palette)
    }

    /// The mouse while an overlay is open: a press anywhere closes it
    /// (and does nothing else — its release is swallowed too); the
    /// wheel moves the palette's pick. Nothing reaches the panes, the
    /// sidebar or a running program.
    pub(super) fn handle_overlay_mouse_press(&mut self) {
        self.mouse.swallow_release = true;
        self.close_overlay();
    }

    pub(super) fn handle_overlay_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        if !matches!(self.popup, PopupState::Palette) {
            return;
        }
        // Same fractional accumulation as terminal scrolling: one
        // trackpad swipe is dozens of small pixel deltas, and must
        // move the pick by rows travelled, not by events received.
        let cell_h = self
            .renderer
            .as_ref()
            .map(|r| r.cell_metrics().height)
            .unwrap_or(16.0);
        self.scroll_accum += match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(position) => position.y as f32 / cell_h,
        };
        let whole = self.scroll_accum.trunc();
        if whole == 0.0 {
            return;
        }
        self.scroll_accum -= whole;
        // Wheel up (positive) moves the pick up.
        self.palette.step(-(whole as i32));
        self.refresh_overlay();
    }

    pub(super) fn close_overlay(&mut self) {
        self.popup = PopupState::Hidden;
        self.scroll_accum = 0.0;
        // The pointer may have moved onto the sidebar meanwhile.
        let pointer = self.mouse.last_cursor_pos;
        self.set_sidebar_hover(self.tab_at_pixel(pointer.x, pointer.y));
        if let Some(renderer) = &mut self.renderer {
            renderer.set_overlay(None);
        }
        self.request_redraw();
    }

    /// Push the open overlay's current content to the renderer. Also
    /// called after a resize, since the panel is laid out per window.
    pub(super) fn refresh_overlay(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        match self.popup {
            PopupState::Shortcuts => {
                renderer.set_overlay(Some(&crate::palette::cheat_sheet(&self.keymap)));
            }
            PopupState::Palette => {
                let capacity = renderer.overlay_body_capacity(true, true);
                renderer.set_overlay(Some(&self.palette.panel(&self.keymap, capacity)));
            }
            PopupState::Hidden | PopupState::Autocomplete | PopupState::Search => return,
        }
        self.request_redraw();
    }

    /// A key while an overlay is open. Always consumed.
    pub(super) fn handle_overlay_key(
        &mut self,
        event: &winit::event::KeyEvent,
        action: Option<Action>,
    ) {
        use winit::keyboard::{Key, NamedKey};
        use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

        // The two toggles work from inside either overlay: the same
        // chord closes, the other one switches.
        match action {
            Some(Action::ShowShortcuts) => return self.toggle_shortcuts(),
            Some(Action::CommandPalette) => return self.toggle_palette(),
            _ => {}
        }
        if matches!(event.logical_key, Key::Named(NamedKey::Escape)) {
            return self.close_overlay();
        }
        if !matches!(self.popup, PopupState::Palette) {
            // The cheat sheet has nothing to type into.
            return;
        }

        match &event.logical_key {
            Key::Named(NamedKey::Enter) => {
                let picked = self.palette.picked();
                self.close_overlay();
                if let Some(action) = picked {
                    self.run_action(action);
                }
                return;
            }
            Key::Named(NamedKey::ArrowDown) => self.palette.step(1),
            Key::Named(NamedKey::ArrowUp) => self.palette.step(-1),
            Key::Named(NamedKey::PageDown) => self.palette.step(10),
            Key::Named(NamedKey::PageUp) => self.palette.step(-10),
            Key::Named(NamedKey::Backspace) => self.palette.backspace(),
            _ => {
                // Chords are not query text.
                if self.modifiers.super_key() || self.modifiers.control_key() {
                    return;
                }
                let Some(text) = event.text_with_all_modifiers() else {
                    return;
                };
                let printable: String = text.chars().filter(|c| !c.is_control()).collect();
                if printable.is_empty() {
                    return;
                }
                self.palette.type_text(&printable);
            }
        }
        self.refresh_overlay();
    }
}
