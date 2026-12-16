//! The settings screen: a page shown in place of the panes, listed
//! in the sidebar after the tabs like a tab of its own.
//!
//! What the rows are and what a press asks for is `crate::settings`.
//! This file opens and closes the page, sends keys and the mouse to
//! it, and carries out a change: in the running window at once, and
//! in the config file, comments and all else left as they were.

mod apply;
mod input;

use flux_renderer::PageHit;
use flux_types::Rect;
use flux_types::num;

use super::{App, PopupState};
use crate::keys::Action;
use crate::mux::Page;
use crate::settings::SettingsState;

impl App {
    /// The settings page is what the window is showing: its tab is
    /// the one in front.
    pub(crate) fn settings_shown(&self) -> bool {
        self.mux
            .focused_tab()
            .is_some_and(|tab| tab.page() == Some(Page::Settings))
    }

    /// Show the settings page (`open_settings`): go to its tab, or
    /// open one after the others.
    pub(crate) fn open_settings(&mut self) {
        if self.settings_shown() {
            return;
        }
        self.mux.open_page(Page::Settings);
        self.after_tab_switch();
    }

    /// The settings page has just come to the front. What belongs to
    /// a pane stays with the pane: a completion menu would otherwise
    /// sit over the page (the find bar is closed on every tab
    /// switch), and a drag begun on a pane would carry on under it.
    /// The page's own state exists from here on.
    pub(crate) fn arrive_on_settings(&mut self) {
        if matches!(self.popup, PopupState::Search | PopupState::Autocomplete) {
            self.dismiss_popup();
        }
        self.end_mouse_drag();
        self.settings.get_or_insert_with(SettingsState::default);
    }

    /// Escape on the page: back to the shell tab it was opened from
    /// (or the nearest there is). The page keeps its tab.
    fn leave_settings(&mut self) {
        match self.mux.shell_behind() {
            Some(index) => self.select_tab(index),
            None => log::error!("the settings page is open with no shell tab to go back to"),
        }
    }

    /// Another tab is about to come to the front: text being typed
    /// into the page is kept, as a click elsewhere on the page keeps
    /// it. Leaving is not cancelling.
    pub(crate) fn leaving_settings(&mut self) {
        if self.settings_shown() {
            self.stop_typing_a_setting(true);
        }
    }

    /// The page's tab is closing: keep what was being typed, then
    /// let go of the page's state.
    pub(crate) fn forget_settings(&mut self) {
        self.stop_typing_a_setting(true);
        self.settings = None;
    }

    /// Where the page goes: the window less the titlebar and sidebar.
    fn settings_area(&self) -> Rect {
        let (left, top) = (self.sidebar_width_px(), self.titlebar_height_px());
        Rect::new(
            left,
            top,
            (num::f32_from_u32(self.screen.width) - left).max(0.0),
            (num::f32_from_u32(self.screen.height) - top).max(0.0),
        )
    }

    /// How many rows the page shows at once in this window.
    fn settings_rows_fit(&self) -> usize {
        match &self.renderer {
            Some(renderer) => renderer.page_rows_that_fit(self.settings_area()),
            None => 1,
        }
    }

    /// The config as the page shows it and steps from: the file's
    /// settings, with what this window has changed for itself since
    /// (text size by `Cmd+=`, the sidebar by `Cmd+B`) in their place.
    /// A row then shows what is on screen, and a press moves from it.
    pub(crate) fn settings_config(&self) -> crate::config::FluxConfig {
        let mut config = self.config.clone();
        config.font.size = self.font_size;
        config.sidebar.visible = self.sidebar_visible;
        config.sidebar.rail = self.sidebar_rail;
        config
    }

    /// What of the page the pointer is over.
    fn settings_under_pointer(&self) -> PageHit {
        let at = self.mouse.last_cursor_pos;
        // An open rail lies over the page, and takes the mouse there.
        if self.pointer_on_sidebar() {
            return PageHit::Outside;
        }
        match &self.renderer {
            Some(renderer) if self.mouse.in_window => {
                renderer.page_hit(num::f32_from_f64(at.x), num::f32_from_f64(at.y))
            }
            _ => PageHit::Outside,
        }
    }

    /// Draw the page as it now is, or take it down if it is not the
    /// thing on show. Called whenever the window, the theme, the
    /// config or the page's own state changes.
    pub(crate) fn refresh_settings(&mut self) {
        let area = self.settings_area();
        let view = match (&self.settings, self.settings_shown()) {
            (Some(state), true) => {
                let theme = match self.config.theme.name.as_deref() {
                    Some(name) => match self.themes.load(name) {
                        Ok(loaded) => loaded.title,
                        // Said when it was loaded; here, its name.
                        Err(_) => name.to_string(),
                    },
                    None => "Colors from the settings file".to_string(),
                };
                let file = match self.watched_config() {
                    Some(file) => super::tabs::short_path(file),
                    None => "not saved: no settings file".to_string(),
                };
                Some(state.view(&self.settings_config(), &theme, &self.theme, &file))
            }
            _ => None,
        };
        let hover = match self.settings_under_pointer() {
            PageHit::Outside | PageHit::Page => None,
            hit => Some(hit),
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.set_page(view.as_ref(), area, hover);
        }
    }
}

/// What an action does when the settings page is the tab in front.
pub(super) enum OnSettings {
    /// It is about tabs, or about Flux as a whole: it runs as ever.
    /// (Closing a pane closes the page's tab; a new tab opens beside
    /// it; the palette opens over it.)
    Runs,
    /// It acts on a pane or the prompt, and a page has neither.
    HasNothingToActOn,
}

pub(super) fn on_settings(action: Action) -> OnSettings {
    match action {
        Action::SplitRight
        | Action::SplitDown
        | Action::ZoomPane
        | Action::FocusPaneLeft
        | Action::FocusPaneRight
        | Action::FocusPaneUp
        | Action::FocusPaneDown
        | Action::Find => OnSettings::HasNothingToActOn,
        // Paste, undo, scrolling, block hops: the prompt's own.
        other if !other.is_global() => OnSettings::HasNothingToActOn,
        _ => OnSettings::Runs,
    }
}
