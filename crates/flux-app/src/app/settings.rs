//! The settings screen: a page shown in place of the panes, listed
//! in the sidebar after the tabs like a tab of its own.
//!
//! What the rows are and what a press asks for is `crate::settings`.
//! This file opens and closes the page, sends keys and the mouse to
//! it, and carries out a change: in the running window at once, and
//! in the config file, comments and all else left as they were.

use flux_renderer::{NoticeTone, PageHit, RowPart};
use flux_types::Rect;
use flux_types::num;
use winit::keyboard::{Key, NamedKey};

use super::{App, KeyInput, PopupState};
use crate::keys::Action;
use crate::mux::Page;
use crate::settings::{Change, Outcome, Setting, SettingsState, Value};

/// The most characters a typed setting may hold.
const TYPED_MOST: usize = 100;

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

    // ---- the mouse ----

    /// The pointer moved while the page is shown. True if it is over
    /// the page (and so over nothing else).
    pub(crate) fn handle_settings_pointer(&mut self) -> bool {
        let over = self.settings_under_pointer() != PageHit::Outside;
        // Cheap enough to redraw on every move: a page is a few dozen
        // rectangles, and the hover mark must follow the pointer.
        self.refresh_settings();
        self.request_redraw();
        over
    }

    /// A mouse press while the page is shown. True if the page took
    /// it; false if it fell outside (the sidebar, the titlebar).
    pub(crate) fn handle_settings_press(&mut self, button: winit::event::MouseButton) -> bool {
        let hit = self.settings_under_pointer();
        if hit == PageHit::Outside {
            return false;
        }
        // The press belongs to the page whatever it lands on; its
        // release must not reach the pane underneath.
        self.mouse.swallow_release = true;
        if button != winit::event::MouseButton::Left {
            return true;
        }
        match hit {
            PageHit::Outside | PageHit::Page => self.stop_typing_a_setting(true),
            PageHit::Section(index) => {
                self.stop_typing_a_setting(true);
                if let Some(state) = &mut self.settings {
                    state.show_section(index);
                }
            }
            PageHit::Row(row, part) => {
                self.stop_typing_a_setting(true);
                if let Some(state) = &mut self.settings {
                    state.focus = Some(row);
                }
                self.press_setting(row, part);
            }
        }
        self.refresh_settings();
        self.request_redraw();
        true
    }

    /// The wheel over the page scrolls its rows.
    pub(crate) fn handle_settings_wheel(&mut self, delta: winit::event::MouseScrollDelta) -> bool {
        if self.settings_under_pointer() == PageHit::Outside {
            return false;
        }
        let row_px = 56.0 * self.ui_scale();
        self.scroll_accum += match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(position) => {
                num::f32_from_f64(position.y) / row_px
            }
        };
        let whole = self.scroll_accum.trunc();
        if whole != 0.0 {
            self.scroll_accum -= whole;
            let fits = self.settings_rows_fit();
            if let Some(state) = &mut self.settings {
                // Wheel up (positive) shows earlier rows.
                state.scroll(-num::i32_from_f32(whole), fits);
            }
            self.refresh_settings();
            self.request_redraw();
        }
        true
    }

    // ---- the keyboard ----

    /// A key while the page is shown and no overlay is over it.
    /// Always consumed: nothing typed here may reach a shell.
    pub(crate) fn handle_settings_key(&mut self, event: &KeyInput) {
        let typing = self
            .settings
            .as_ref()
            .is_some_and(|state| state.typing.is_some());
        if typing {
            return self.type_into_setting(event);
        }

        let fits = self.settings_rows_fit();
        let focus = self.settings.as_ref().and_then(|state| state.focus);
        let sections = crate::settings::sections().len();
        match &event.logical {
            Key::Named(NamedKey::Escape) => return self.leave_settings(),
            Key::Named(NamedKey::ArrowDown) => self.step_settings(1, fits),
            Key::Named(NamedKey::ArrowUp) => self.step_settings(-1, fits),
            Key::Named(NamedKey::PageDown) => self.step_settings(num::i32_from_usize(fits), fits),
            Key::Named(NamedKey::PageUp) => self.step_settings(-num::i32_from_usize(fits), fits),
            Key::Named(NamedKey::Tab) => {
                if let Some(state) = &mut self.settings {
                    let next = if self.modifiers.shift_key() {
                        (state.section + sections - 1) % sections
                    } else {
                        (state.section + 1) % sections
                    };
                    state.show_section(next);
                }
            }
            Key::Named(NamedKey::ArrowRight) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::More);
                }
            }
            Key::Named(NamedKey::ArrowLeft) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Less);
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Control);
                }
            }
            Key::Character(space) if space.as_str() == " " => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Control);
                }
            }
            _ => {}
        }
        self.refresh_settings();
        self.request_redraw();
    }

    /// A key while a setting's value is being typed: Enter takes
    /// it, Esc drops it, anything else edits it.
    fn type_into_setting(&mut self, event: &KeyInput) {
        match &event.logical {
            Key::Named(NamedKey::Enter) => self.stop_typing_a_setting(true),
            Key::Named(NamedKey::Escape) => self.stop_typing_a_setting(false),
            Key::Named(NamedKey::Backspace) => {
                if let Some((_, text)) = self.settings.as_mut().and_then(|s| s.typing.as_mut()) {
                    text.pop();
                }
            }
            _ => {
                // Chords are not text.
                let chord = self.modifiers.super_key() || self.modifiers.control_key();
                let printable: String = event
                    .text
                    .as_deref()
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect();
                if !chord
                    && let Some((_, text)) = self.settings.as_mut().and_then(|s| s.typing.as_mut())
                {
                    let room = TYPED_MOST.saturating_sub(text.chars().count());
                    text.extend(printable.chars().take(room));
                }
            }
        }
        self.refresh_settings();
        self.request_redraw();
    }

    fn step_settings(&mut self, by: i32, fits: usize) {
        if let Some(state) = &mut self.settings {
            state.step(by, fits);
        }
    }

    // ---- changing a setting ----

    /// Press `part` of row `row` of the section on show.
    fn press_setting(&mut self, row: usize, part: RowPart) {
        let Some(state) = &self.settings else {
            return;
        };
        let Some(setting) = state.rows().get(row).copied() else {
            log::error!("a press on settings row {row}, which the section does not have");
            return;
        };
        // The arrow keys ask a toggle for "less" and "more": off, on.
        let shown = self.settings_config();
        let outcome = match (setting.pressed(RowPart::Control, &shown, &self.theme), part) {
            (Outcome::Set(change), RowPart::Less | RowPart::More)
                if matches!(change.value, Value::Bool(_)) =>
            {
                let want = part == RowPart::More;
                if change.value == Value::Bool(want) {
                    Outcome::Set(change)
                } else {
                    Outcome::Nothing
                }
            }
            _ => setting.pressed(part, &shown, &self.theme),
        };
        match outcome {
            Outcome::Nothing => {}
            Outcome::Set(change) => self.apply_setting(&change),
            Outcome::Edit(text) => {
                // Only a press on the field itself starts typing.
                if part == RowPart::Control
                    && let Some(state) = &mut self.settings
                {
                    state.typing = Some((setting, text));
                }
            }
            Outcome::Run(action) => {
                if part == RowPart::Control {
                    self.run_action(action);
                }
            }
        }
    }

    /// End typing into a row: keep what was typed, or drop it.
    fn stop_typing_a_setting(&mut self, keep: bool) {
        let Some((setting, text)) = self.settings.as_mut().and_then(|state| state.typing.take())
        else {
            return;
        };
        if !keep {
            return;
        }
        let typed = setting.typed(&text).and_then(|change| match &change.value {
            // A font that is not installed would be swapped for some
            // other without a word: refuse it by name instead.
            Value::Text(family)
                if setting == Setting::FontFamily
                    && self
                        .renderer
                        .as_ref()
                        .is_some_and(|renderer| !renderer.has_font_family(family)) =>
            {
                Err(format!("no font named \"{family}\" is installed"))
            }
            _ => Ok(change),
        });
        match typed {
            Ok(change) => {
                // Typed back as it was: nothing to do or to write. (A
                // color is not in the config; setting it checks for
                // itself.)
                let mut after = self.config.clone();
                if !change.apply(&mut after) {
                    return;
                }
                if after != self.config || matches!(change.setting, Setting::Color(_)) {
                    self.apply_setting(&change);
                }
            }
            Err(why) => self.flash_notice(format!("not changed — {why}"), NoticeTone::Warning),
        }
    }

    /// Carry out a change: in this window now, and in the config file.
    pub(crate) fn apply_setting(&mut self, change: &Change) {
        if let (Setting::Color(slot), Value::Text(hex)) = (change.setting, &change.value) {
            return self.set_theme_color(slot, hex);
        }
        // Take in any save of the file not yet seen: what is written
        // below goes on top of the file as it now is, and must not
        // hide a change made to it.
        self.poll_config_now();
        if !change.apply(&mut self.config) {
            // Said in the log by `apply`. A value of the wrong kind
            // is not written to the config file either.
            return;
        }
        match change.setting {
            Setting::FontSize => {
                let size = self.config.font.size;
                self.set_font_size(size);
            }
            Setting::FontFamily | Setting::LineHeight => self.refit_font(),
            Setting::UiSize => self.apply_ui_font(),
            Setting::Padding => {
                if let Some(mut renderer) = self.renderer.take() {
                    self.configure_renderer(&mut renderer);
                    self.renderer = Some(renderer);
                }
                self.relayout_everything();
            }
            Setting::SidebarVisible => {
                self.sidebar_visible = self.config.sidebar.visible;
                self.relayout_everything();
            }
            Setting::SidebarWidth => self.relayout_everything(),
            Setting::SidebarRail => {
                self.sidebar_rail = self.config.sidebar.rail;
                self.rail = crate::rail::Reveal::closed(std::time::Instant::now());
                self.relayout_everything();
            }
            // Read each time the rail sets off.
            #[expect(
                clippy::match_same_arms,
                reason = "each arm that does nothing has its own reason, given in the comment above it"
            )]
            Setting::SidebarAnimate => {}
            // Part of the theme in force: work it out again.
            Setting::BoldBright => self.retheme(false),
            Setting::InputColor => self.update_input_display(),
            Setting::CursorUnderline | Setting::CursorBlink => self.apply_cursor_look(),
            // Read when a session is opened and when a pane is made.
            Setting::RestoreTabs | Setting::ScrollbackLines => {}
            Setting::Theme | Setting::ConfigFile | Setting::Shortcuts | Setting::Color(_) => {
                log::error!("{:?} is not a value the settings page sets", change.setting);
            }
        }
        self.write_setting(change);
        self.refresh_settings();
        self.request_redraw();
    }

    /// Set one color of the theme in use. The user's own theme is
    /// changed in its file. A built-in theme is left as shipped: a
    /// copy is made in the themes folder, the color set in the copy,
    /// and the copy becomes the theme in use (and is named in the
    /// config).
    fn set_theme_color(&mut self, slot: crate::theme::Slot, hex: &str) {
        let Some(color) = flux_types::Color::from_hex(hex) else {
            log::error!("{hex:?} reached the theme as a color and is not one");
            return;
        };
        // On top of the files as they now are.
        self.poll_config_now();
        // As a hex code, which is all a theme file can hold: many
        // worked-out colors fall between two codes, and typing such
        // a color's own code back must not count as a change.
        let Some(now) = slot.color_in(&self.theme) else {
            // Said in the log by `color_in`. A slot that cannot be
            // read is not written to a theme file.
            return;
        };
        if now.to_hex() == color.to_hex() {
            return;
        }
        let before = self.config.theme.name.clone();
        let name = match self
            .themes
            .set_color(before.as_deref(), &self.theme, slot, color)
        {
            Ok(name) => name,
            Err(e) => {
                log::error!("could not set {}: {e:#}", slot.key());
                let why: String = format!("{e:#}").chars().take(70).collect();
                self.flash_notice(format!("color not changed — {why}"), NoticeTone::Warning);
                return;
            }
        };
        if before.as_deref() != Some(name.as_str()) {
            // A copy was made: it is the theme from now on.
            let change = Change {
                setting: Setting::Theme,
                value: Value::Text(name.clone()),
            };
            if !change.apply(&mut self.config) {
                return;
            }
            if !self.write_setting(&change) {
                // The config still names the old theme, so the copy
                // would be forgotten at the next look at the file and
                // made again at the next edit. Undo it, and say so.
                self.themes.discard(&name);
                self.config.theme.name = before;
                // In place of the general wording: here nothing
                // changed, in the window or anywhere.
                self.flash_notice(
                    "color not changed — the settings file could not be written".into(),
                    NoticeTone::Warning,
                );
                return;
            }
            let title = match self.themes.load(&name) {
                Ok(loaded) => loaded.title,
                Err(e) => {
                    log::error!("the theme just written does not load: {e:#}");
                    name.clone()
                }
            };
            self.flash_after(format!("now editing a copy: {title}"), NoticeTone::Info);
        }
        // From the file just written; and it is Flux's own write,
        // not an edit to take in at the next look.
        self.retheme(false);
        self.config_was_written();
        self.refresh_settings();
        self.request_redraw();
    }

    pub(super) fn relayout_everything(&mut self) {
        self.forget_sidebar();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
    }

    /// Put `change` in the config file. A failure is said, and the
    /// change holds for this window.
    ///
    /// False only for a file that was there to write and could not be.
    fn write_setting(&mut self, change: &Change) -> bool {
        let Some(file) = self.watched_config().map(std::path::Path::to_path_buf) else {
            // No config file is being followed (as in tests of other
            // things): the change holds for this window.
            return true;
        };
        let value = match &change.value {
            Value::Bool(v) => toml_edit::Value::from(*v),
            Value::Int(v) => toml_edit::Value::from(*v),
            Value::Float(v) if v.fract() == 0.0 && change.setting.whole_numbers_are_integers() => {
                toml_edit::Value::from(num::i64_from_f64(*v))
            }
            Value::Float(v) => toml_edit::Value::from(*v),
            Value::Text(v) => toml_edit::Value::from(v.as_str()),
        };
        let values: Vec<(&str, &str, toml_edit::Value)> = change
            .keys()
            .into_iter()
            .map(|(table, key)| (table, key, value.clone()))
            .collect();
        match crate::config::set_values(&file, &values) {
            // Flux wrote this itself: nothing to re-read, and the
            // file as last read now holds this change too.
            Ok(()) => {
                self.setting_was_written(change);
                true
            }
            Err(e) => {
                log::error!(
                    "could not write {:?} to {}: {e:#}",
                    change.setting,
                    file.display()
                );
                self.flash_notice(
                    "changed for this window only — the settings file could not be written".into(),
                    NoticeTone::Warning,
                );
                false
            }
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
