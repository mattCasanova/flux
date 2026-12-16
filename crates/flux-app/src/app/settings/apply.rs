//! Carrying out a change to a setting: in the running window at
//! once, and in the config file.

use flux_renderer::NoticeTone;
use flux_types::num;

use super::super::App;
use crate::settings::{Change, Setting, Value};

impl App {
    /// Carry out a change: in this window now, and in the config file.
    pub(crate) fn apply_setting(&mut self, change: &Change) {
        if let (Setting::Color(slot), Value::Text(hex)) = (change.setting, &change.value) {
            return self.set_theme_color(slot, hex);
        }
        // Take in any save of the file not yet seen: what is written
        // below goes on top of the file as it now is, and must not
        // hide a change made to it.
        self.poll_config_now();
        if !change.apply(&mut self.prefs.config) {
            // Said in the log by `apply`. A value of the wrong kind
            // is not written to the config file either.
            return;
        }
        match change.setting {
            Setting::FontSize => {
                let size = self.prefs.config.font.size;
                self.set_font_size(size);
            }
            Setting::FontFamily | Setting::LineHeight => self.refit_font(),
            Setting::UiSize => self.apply_ui_font(),
            Setting::Padding => {
                if let Some(mut renderer) = self.view.renderer.take() {
                    self.configure_renderer(&mut renderer);
                    self.view.renderer = Some(renderer);
                }
                self.relayout_everything();
            }
            Setting::SidebarVisible => {
                self.sidebar.visible = self.prefs.config.sidebar.visible;
                self.relayout_everything();
            }
            Setting::SidebarWidth => self.relayout_everything(),
            Setting::SidebarRail => {
                self.sidebar.as_rail = self.prefs.config.sidebar.rail;
                self.sidebar.rail = crate::rail::Reveal::closed(self.now());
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
            // Read when it is needed: when a session is opened, when
            // a pane is made, when a program asks to write the
            // clipboard, when Flux is asked to quit, each time Tab
            // asks for completion.
            Setting::RestoreTabs
            | Setting::ScrollbackLines
            | Setting::ClipboardWrite
            | Setting::ConfirmQuit
            | Setting::CompletionHidden => {}
            Setting::Theme | Setting::ConfigFile | Setting::Shortcuts | Setting::Color(_) => {
                log::error!("{:?} is not a value the settings page sets", change.setting);
            }
        }
        self.write_setting(change);
        self.refresh_settings();
        self.view.request_redraw();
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
        let Some(now) = slot.color_in(&self.prefs.theme) else {
            // Said in the log by `color_in`. A slot that cannot be
            // read is not written to a theme file.
            return;
        };
        if now.to_hex() == color.to_hex() {
            return;
        }
        let before = self.prefs.config.theme.name.clone();
        let name =
            match self
                .prefs
                .themes
                .set_color(before.as_deref(), &self.prefs.theme, slot, color)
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
            if !change.apply(&mut self.prefs.config) {
                return;
            }
            if !self.write_setting(&change) {
                // The config still names the old theme, so the copy
                // would be forgotten at the next look at the file and
                // made again at the next edit. Undo it, and say so.
                self.prefs.themes.discard(&name);
                self.prefs.config.theme.name = before;
                // In place of the general wording: here nothing
                // changed, in the window or anywhere.
                self.flash_notice(
                    "color not changed — the settings file could not be written".into(),
                    NoticeTone::Warning,
                );
                return;
            }
            let title = match self.prefs.themes.load(&name) {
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
        self.prefs.config_was_written();
        self.refresh_settings();
        self.view.request_redraw();
    }

    pub(in crate::app) fn relayout_everything(&mut self) {
        self.sidebar.forget();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
    }

    /// Put `change` in the config file. A failure is said, and the
    /// change holds for this window.
    ///
    /// False only for a file that was there to write and could not be.
    fn write_setting(&mut self, change: &Change) -> bool {
        let Some(file) = self
            .prefs
            .watched_config()
            .map(std::path::Path::to_path_buf)
        else {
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
                self.prefs.setting_was_written(change);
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
