//! The modal overlays: the shortcut cheat sheet, the command palette,
//! the menus hung from a thing (`menu.rs`) and the theme picker.
//! Content comes from `crate::palette` and `crate::theme_picker`
//! (pure); this file opens and closes them and routes keys while one
//! is up.
//!
//! All are modal: while one is open it sees every key first — global
//! shortcuts included — so nothing happens behind it.
//!
//! The theme picker shows the highlighted theme in the live window.
//! That is a preview only: the config is not touched until Enter, and
//! leaving any other way puts back the theme that was there.

mod menu;
mod plus_menu;
mod state;

pub(crate) use menu::{MenuAnchor, OpenMenu};
pub(crate) use state::{Overlays, PopupState};

use flux_renderer::{NoticeTone, OverlayHit};
use flux_types::num;

use super::App;

use crate::keys::Action;

impl App {
    /// Close whatever overlay or popup is up so a new one can open.
    pub(super) fn dismiss_popup(&mut self) {
        match self.overlays.popup {
            PopupState::Hidden => {}
            PopupState::Search => self.close_search(),
            PopupState::Autocomplete => {
                self.typing.autocomplete.dismiss();
                self.overlays.popup = PopupState::Hidden;
                if let Some(renderer) = &mut self.view.renderer {
                    renderer.hide_autocomplete_popup();
                }
                self.completion_drawn = None;
            }
            PopupState::Shortcuts
            | PopupState::Palette
            | PopupState::Menu(_)
            | PopupState::Themes => {
                self.close_overlay();
            }
        }
    }

    pub(super) fn toggle_shortcuts(&mut self) {
        if matches!(self.overlays.popup, PopupState::Shortcuts) {
            self.close_overlay();
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.overlays.popup = PopupState::Shortcuts;
        self.aim_rail();
        self.refresh_overlay();
    }

    pub(super) fn toggle_palette(&mut self) {
        if matches!(self.overlays.popup, PopupState::Palette) {
            self.close_overlay();
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.mouse.scroll_accum = 0.0;
        self.overlays.palette = crate::palette::Palette {
            pty_owns_keyboard: self.term.pty_owns_keyboard(),
            ..Default::default()
        };
        self.overlays.popup = PopupState::Palette;
        self.aim_rail();
        self.refresh_overlay();
    }

    /// Open the theme picker on the theme in use, or close it and
    /// put that theme back.
    pub(super) fn toggle_theme_picker(&mut self) {
        if matches!(self.overlays.popup, PopupState::Themes) {
            self.close_overlay();
            return;
        }
        self.dismiss_popup();
        self.end_mouse_drag();
        self.set_sidebar_hover(None);
        self.mouse.scroll_accum = 0.0;
        self.overlays.theme_picker = crate::theme_picker::ThemePicker::open(
            &self.prefs.themes,
            self.prefs.config.theme.name.as_deref(),
        );
        self.overlays.theme_before_pick =
            Some((self.prefs.theme.clone(), self.prefs.theme_problems.clone()));
        self.overlays.popup = PopupState::Themes;
        self.aim_rail();
        self.preview_picked_theme();
    }

    /// Show the highlighted theme in the window, and redraw the
    /// picker over it. With nothing highlighted (no theme matches
    /// what was typed) the theme from before stays on show.
    pub(super) fn preview_picked_theme(&mut self) {
        let theme = match self.overlays.theme_picker.picked() {
            Some(entry) => Some(entry.theme.clone()),
            None => self
                .overlays
                .theme_before_pick
                .as_ref()
                .map(|(theme, _)| theme.clone()),
        };
        if let Some(mut theme) = theme {
            // A theme is colors. What the config says of how they are
            // used goes with whichever theme is on show.
            theme.bold_is_bright = self.prefs.config.theme.bold_is_bright.unwrap_or(true);
            self.apply_theme(theme);
        }
        self.refresh_overlay();
    }

    /// Enter in the picker: the highlighted theme is the theme from
    /// now on. Its name goes into the config file, comments and all
    /// else left as they were.
    fn keep_picked_theme(&mut self) {
        let Some(entry) = self.overlays.theme_picker.picked().cloned() else {
            // Nothing highlighted: Enter keeps nothing.
            return self.close_overlay();
        };
        // Close first, putting the old theme back, and take in any
        // save not yet seen: what is written below must go on top of
        // the file as it now is, and must not hide a change to it.
        self.close_overlay();
        self.poll_config_now();

        let already = self.prefs.config.theme.name.as_deref() == Some(entry.name.as_str());
        self.prefs.config.theme.name = Some(entry.name.clone());
        // From the files as they are now, not from the copy the
        // picker read when it opened: the theme's own file may have
        // been saved since. Faults in it are said.
        self.retheme(false);

        let Some(file) = self
            .prefs
            .watched_config()
            .map(std::path::Path::to_path_buf)
        else {
            // No config file is being followed (as in tests of other
            // things): the choice holds for this window.
            return;
        };
        if already {
            // The config says so already: nothing to write.
            return;
        }
        if self.prefs.themes.load(&entry.name).is_err() {
            // Its file went away while the picker was open. That has
            // just been said; do not write a name that leads nowhere.
            return;
        }
        match flux_config::set_theme_name(&file, &entry.name) {
            Ok(()) => {
                // Flux wrote this itself: nothing to re-read.
                self.prefs.config_was_written();
                if self.prefs.theme_problems.is_empty() {
                    // In turn: the look just before may have had
                    // something to say about another setting.
                    self.flash_after(format!("theme: {}", entry.title), NoticeTone::Info);
                }
            }
            Err(e) => {
                log::error!("could not write the theme to {}: {e:#}", file.display());
                self.flash_notice(
                    "theme kept for this window only — the config could not be written".into(),
                    NoticeTone::Warning,
                );
            }
        }
    }

    /// What of the open overlay the pointer is over.
    fn overlay_under_pointer(&self) -> OverlayHit {
        let at = self.mouse.last_cursor_pos;
        match &self.view.renderer {
            Some(renderer) if self.mouse.in_window => {
                renderer.overlay_hit(num::f32_from_f64(at.x), num::f32_from_f64(at.y))
            }
            _ => OverlayHit::Outside,
        }
    }

    /// The pointer moved over an open overlay: mark the row under it.
    /// The selection stays where the keys left it.
    pub(super) fn handle_overlay_pointer(&mut self) {
        if self.asking_to_quit() {
            return self.point_at_quit_dialog();
        }
        let row = match self.overlay_under_pointer() {
            OverlayHit::Row(row) => Some(row),
            OverlayHit::Panel | OverlayHit::Outside => None,
        };
        let marks = self
            .overlay_drawn
            .as_ref()
            .is_some_and(|strip| strip.panel.picks());
        let Some(strip) = self.overlay_drawn.as_mut() else {
            return;
        };
        if strip.hover == row {
            return;
        }
        strip.hover = row;
        if !marks {
            return;
        }
        self.draw_footer();
        self.view.request_redraw();
    }

    /// The mouse while an overlay is open. A press while a menu is open
    /// is the menu's (`menu.rs`). A left press on a row of the palette
    /// or the theme picker picks it, as Enter would. A press elsewhere
    /// on their panel does nothing; one outside it closes the overlay.
    /// Either way the press and its release go no further: nothing
    /// reaches the panes, the sidebar or a running program.
    pub(super) fn handle_overlay_mouse_press(&mut self, button: flux_types::Button) {
        self.mouse.swallow_release = true;
        if self.asking_to_quit() {
            return self.press_quit_dialog(button);
        }
        if matches!(self.overlays.popup, PopupState::Menu(_)) {
            return self.press_on_menu(button);
        }
        // The shortcut sheet has nothing to pick: any press puts it
        // away, as it always has.
        if matches!(self.overlays.popup, PopupState::Shortcuts) {
            return self.close_overlay();
        }
        let Some(row) = self.row_to_pick(button) else {
            return;
        };
        // Rows are counted from the first one shown; the lists count
        // from their own start. The selected row is known both ways.
        let shown_selected = self
            .view
            .renderer
            .as_ref()
            .and_then(flux_renderer::Renderer::overlay_selected);
        match self.overlays.popup {
            PopupState::Palette => {
                let Some(shown) = shown_selected else {
                    log::error!("a palette row was clicked but the palette shows no selection");
                    return;
                };
                let first = self.overlays.palette.selected.saturating_sub(shown);
                self.overlays.palette.select(first + row);
                let picked = self.overlays.palette.picked();
                self.close_overlay();
                if let Some(action) = picked {
                    self.run_action(action);
                }
                if self.overlays.modal_open() {
                    // The row opened another overlay under the pointer.
                    self.guard_pointer();
                }
            }
            PopupState::Themes => {
                let first = match shown_selected {
                    Some(shown) => self.overlays.theme_picker.selected.saturating_sub(shown),
                    // Nothing highlighted yet: the list is at its top.
                    None => 0,
                };
                self.overlays.theme_picker.select(first + row);
                self.keep_picked_theme();
            }
            PopupState::Shortcuts
            | PopupState::Menu(_)
            | PopupState::Hidden
            | PopupState::Autocomplete
            | PopupState::Search => {
                log::error!("a row was clicked in an overlay that has none to pick");
            }
        }
    }

    /// The row of the open overlay this press picks, if any. Off the
    /// panel the overlay closes; on the panel but no row, nothing. Only
    /// the left button picks, and not the second click of a
    /// double-click on what opened the overlay.
    fn row_to_pick(&mut self, button: flux_types::Button) -> Option<usize> {
        let row = match self.overlay_under_pointer() {
            OverlayHit::Outside => {
                self.close_overlay();
                return None;
            }
            OverlayHit::Panel => return None,
            OverlayHit::Row(row) => row,
        };
        (button == flux_types::Button::Left && !self.pointer_is_on_click_guard()).then_some(row)
    }

    pub(super) fn handle_overlay_wheel(&mut self, delta: flux_types::Wheel) {
        if !matches!(
            self.overlays.popup,
            PopupState::Palette | PopupState::Themes
        ) {
            return;
        }
        // Same fractional accumulation as terminal scrolling: one
        // trackpad swipe is dozens of small pixel deltas, and must
        // move the pick by rows travelled, not by events received.
        let cell_h = self
            .view
            .renderer
            .as_ref()
            .map_or(16.0, |r| r.cell_metrics().height);
        self.mouse.scroll_accum += match delta {
            flux_types::Wheel::Lines(_, y) => y,
            flux_types::Wheel::Pixels(position) => num::f32_from_f64(position.y) / cell_h,
        };
        let whole = self.mouse.scroll_accum.trunc();
        if whole == 0.0 {
            return;
        }
        self.mouse.scroll_accum -= whole;
        // Wheel up (positive) moves the pick up.
        if matches!(self.overlays.popup, PopupState::Themes) {
            self.overlays.theme_picker.step(-num::i32_from_f32(whole));
            return self.preview_picked_theme();
        }
        self.overlays.palette.step(-num::i32_from_f32(whole));
        self.refresh_overlay();
    }

    pub(super) fn close_overlay(&mut self) {
        self.overlays.popup = PopupState::Hidden;
        self.mouse.click_guard = None;
        // A theme picker left without Enter: the theme on show was
        // only a preview. Put back the one from before.
        if let Some((theme, problems)) = self.overlays.theme_before_pick.take() {
            self.prefs.theme_problems = problems;
            self.apply_theme(theme);
            if std::mem::take(&mut self.overlays.theme_faults_unsaid) {
                self.report_theme_problems();
            }
        }
        self.mouse.scroll_accum = 0.0;
        // The pointer may have moved onto the sidebar meanwhile. And
        // the plus, lit for its menu, may be left lit for nothing; a
        // block's dots likewise.
        self.hover_under_pointer();
        self.correct_block_hover();
        self.update_sidebar();
        self.aim_rail();
        self.overlay_drawn = None;
        // The page under the overlay may show what the overlay chose.
        self.refresh_settings();
        self.view.request_redraw();
    }

    /// Push the open overlay's current content to the renderer. Also
    /// called after a resize, since the panel is laid out per window.
    pub(super) fn refresh_overlay(&mut self) {
        self.refresh_quit_dialog();
        let Some(renderer) = &self.view.renderer else {
            return;
        };
        let panel = match &self.overlays.popup {
            PopupState::Shortcuts => crate::palette::cheat_sheet(&self.prefs.keymap),
            PopupState::Palette => {
                let capacity = renderer.overlay_body_capacity(true, true);
                self.overlays.palette.panel(&self.prefs.keymap, capacity)
            }
            // Hung from its anchor as it is now: the plus's place moves
            // with the scale. With nothing to hang from, it closes.
            PopupState::Menu(open) => match self.menu_panel(open) {
                Some(panel) => panel,
                None => return self.close_overlay(),
            },
            PopupState::Themes => {
                let capacity = renderer.overlay_body_capacity(true, true);
                self.overlays.theme_picker.panel(capacity)
            }
            PopupState::Hidden | PopupState::Autocomplete | PopupState::Search => return,
        };
        let hover = self.overlay_drawn.as_ref().and_then(|strip| strip.hover);
        self.overlay_drawn = Some(flux_types::OverlayStrip { panel, hover });
        self.draw_footer();
        // The rows may have moved under a pointer that did not. A
        // popup just opened covers the dots.
        self.handle_overlay_pointer();
        self.correct_block_hover();
        self.view.request_redraw();
    }

    /// A key while an overlay is open. Always consumed.
    pub(super) fn handle_overlay_key(&mut self, event: &super::KeyInput, action: Option<Action>) {
        use flux_types::{Key, NamedKey};

        // The toggles work from inside any overlay: the same chord
        // closes, another one switches.
        if let Some(action) = action
            && action.toggles_overlay()
        {
            self.run_action(action);
            return;
        }
        if matches!(event.logical, Key::Named(NamedKey::Escape)) {
            return self.close_overlay();
        }
        let themes = match self.overlays.popup {
            PopupState::Palette => false,
            PopupState::Themes => true,
            // A menu has no query: its keys never reach the lists'.
            PopupState::Menu(_) => return self.key_in_menu(event),
            // The cheat sheet has nothing to type into, and the rest
            // are not modal: their keys never come here.
            PopupState::Shortcuts
            | PopupState::Hidden
            | PopupState::Autocomplete
            | PopupState::Search => return,
        };
        if matches!(event.logical, Key::Named(NamedKey::Enter)) {
            return self.take_picked(themes);
        }
        let Some(step) = self.list_move(event) else {
            return;
        };
        if themes {
            match step {
                ListMove::Step(by) => self.overlays.theme_picker.step(by),
                ListMove::Backspace => self.overlays.theme_picker.backspace(),
                ListMove::Type(text) => self.overlays.theme_picker.type_text(&text),
            }
            return self.preview_picked_theme();
        }
        match step {
            ListMove::Step(by) => self.overlays.palette.step(by),
            ListMove::Backspace => self.overlays.palette.backspace(),
            ListMove::Type(text) => self.overlays.palette.type_text(&text),
        }
        self.refresh_overlay();
    }

    /// Enter in a list: keep the theme stood on, or close the
    /// palette and run the action stood on.
    fn take_picked(&mut self, themes: bool) {
        if themes {
            return self.keep_picked_theme();
        }
        let picked = self.overlays.palette.picked();
        self.close_overlay();
        if let Some(action) = picked {
            self.run_action(action);
        }
    }

    /// What a key does to an overlay's list, if anything.
    fn list_move(&self, event: &super::KeyInput) -> Option<ListMove> {
        use flux_types::{Key, NamedKey};
        Some(match &event.logical {
            Key::Named(NamedKey::ArrowDown) => ListMove::Step(1),
            Key::Named(NamedKey::ArrowUp) => ListMove::Step(-1),
            Key::Named(NamedKey::PageDown) => ListMove::Step(10),
            Key::Named(NamedKey::PageUp) => ListMove::Step(-10),
            Key::Named(NamedKey::Backspace) => ListMove::Backspace,
            Key::Named(_) | Key::Character(_) | Key::Dead(_) | Key::Unidentified => {
                // Chords are not query text.
                if self.modifiers.super_key() || self.modifiers.control_key() {
                    return None;
                }
                let text = event.text.as_deref()?;
                let printable: String = text.chars().filter(|c| !c.is_control()).collect();
                if printable.is_empty() {
                    return None;
                }
                ListMove::Type(printable)
            }
        })
    }
}

/// What a key does to the list in the palette or the theme picker.
enum ListMove {
    Step(i32),
    Backspace,
    Type(String),
}
