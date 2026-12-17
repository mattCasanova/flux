//! What the user has asked for: the config, the colors and keys
//! worked out from it, and the watch kept on its files.

use std::path::{Path, PathBuf};
use std::time::Instant;

use flux_renderer::NoticeTone;
use flux_types::Color;

use super::App;
use crate::config::FluxConfig;
use crate::keys::Keymap;
use crate::watch::ConfigWatch;

/// The config in force and what follows from it.
pub(crate) struct Preferences {
    pub(crate) config: FluxConfig,
    /// Where themes are loaded from.
    pub(crate) themes: crate::theme::Themes,
    /// The colors in use. Worked out from the config once, and again
    /// when the theme changes; never per pane.
    pub(crate) theme: flux_types::ResolvedTheme,
    /// What was wrong with the theme asked for, for the screen.
    pub(crate) theme_problems: Vec<String>,
    /// The config and theme files being followed for changes, once
    /// `watch_config` has been called.
    pub(crate) watch: Option<ConfigWatch>,
    /// Chord → action bindings: platform defaults + `[keys]`.
    pub(crate) keymap: Keymap,
}

impl Preferences {
    /// `config` with the built-in themes, and no file followed yet.
    pub(crate) fn new(config: FluxConfig) -> Self {
        let keymap = Keymap::defaults().with_overrides(&config.keys);
        let themes = crate::theme::Themes::built_in();
        let (theme, theme_problems) = config.theme.resolve_with(&themes);
        config.scrollback.say_if_neither();
        Self {
            config,
            themes,
            theme,
            theme_problems,
            watch: None,
            keymap,
        }
    }

    /// Load themes from `themes` from now on, and work the colors out
    /// again. For before the window exists: nothing is redrawn.
    pub(crate) fn use_themes(&mut self, themes: crate::theme::Themes) {
        self.themes = themes;
        let (theme, problems) = self.config.theme.resolve_with(&self.themes);
        self.theme = theme;
        self.theme_problems = problems;
    }

    /// Follow `config` (and the theme file it leads to) from `now` on.
    pub(crate) fn watch_config(&mut self, config: PathBuf, now: Instant) {
        self.watch = Some(ConfigWatch::new(
            config,
            self.config.clone(),
            self.theme_file(),
            now,
        ));
    }

    /// The config file being followed, if one is.
    pub(crate) fn watched_config(&self) -> Option<&Path> {
        self.watch.as_ref().map(ConfigWatch::file)
    }

    /// Flux itself has just written the config and already holds
    /// what it wrote: note the file as seen, so the next look does
    /// not take it for the user's edit, and follow the theme file
    /// the config now leads to.
    pub(crate) fn config_was_written(&mut self) {
        let theme_file = self.theme_file();
        let theme = self.config.theme.clone();
        if let Some(watch) = &mut self.watch {
            watch.wrote_config(|config| config.theme = theme);
            watch.follow_theme(theme_file);
        }
    }

    /// Flux has just written `change` to the config: note the file
    /// as seen, and that what was last read from it now holds the
    /// change too — the next save by the user must not report it.
    pub(crate) fn setting_was_written(&mut self, change: &crate::settings::Change) {
        if let Some(watch) = &mut self.watch {
            watch.wrote_config(|config| {
                // Applied to the window before it was written, so
                // a value of the wrong kind never gets this far. If
                // one does, the file and what was last read from it
                // no longer agree.
                if !change.apply(config) {
                    log::error!(
                        "{:?} was written to the config file, but not noted as read from it: \
                         the next look at the file will take it for an edit",
                        change.setting
                    );
                }
            });
        }
    }

    /// The file the theme in use was read from, if it is the user's.
    pub(crate) fn theme_file(&self) -> Option<PathBuf> {
        self.themes.file_of(self.config.theme.name.as_deref()?)
    }

    /// Hand `renderer` the colors in use: the window's background,
    /// the chrome's, and the padding's tint while scrolled up, which
    /// follows the theme when the config asks for the theme's own.
    pub(crate) fn show_colors(&self, renderer: &mut flux_renderer::Renderer) {
        renderer.set_clear_color(self.theme.background);
        renderer.set_ui_theme(self.theme.ui.clone());
        renderer.set_scrolled_background(self.config.scrollback.tint(&self.theme.ui));
    }

    /// What fills the padding while a full-screen program runs
    /// (`[theme] alt_screen_background`).
    pub(crate) fn alt_bg_policy(&self) -> flux_renderer::AltBgPolicy {
        match self.config.theme.alt_screen_background.as_deref() {
            None | Some("sync") => flux_renderer::AltBgPolicy::Sync,
            Some("theme") => flux_renderer::AltBgPolicy::Theme,
            Some(hex) => {
                if let Some(color) = Color::from_hex(hex) {
                    flux_renderer::AltBgPolicy::Fixed(color)
                } else {
                    log::warn!("invalid [theme] alt_screen_background {hex:?}; using \"sync\"");
                    flux_renderer::AltBgPolicy::Sync
                }
            }
        }
    }

    /// Default glyph style applied to cells with no BOLD/ITALIC flag —
    /// read from `[font] weight` and `[font] style` in the config file.
    pub(crate) fn default_glyph_style(&self) -> flux_renderer::GlyphStyle {
        let bold = self.config.font.weight.eq_ignore_ascii_case("bold");
        let italic = self.config.font.style.eq_ignore_ascii_case("italic");
        flux_renderer::GlyphStyle::from_flags(bold, italic)
    }
}

impl App {
    /// Open the config file in the desktop's text editor
    /// (`open_config`). Flux reads it at startup, so the notice says
    /// when an edit takes effect.
    pub(super) fn open_config_file(&mut self) {
        let path = crate::platform::config_file();
        match (self.desktop.open_file)(&path) {
            // The opener has only been started: say what is happening,
            // not that it worked.
            Ok(()) => self.flash_notice(
                "opening the config file — a theme change applies when you save".into(),
                NoticeTone::Info,
            ),
            Err(e) => {
                log::error!("could not open {}: {e}", path.display());
                self.flash_notice(
                    format!("could not open the config file: {e}"),
                    NoticeTone::Warning,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Change, Setting, Value};
    use flux_testlog::{at, logged};

    /// A change that cannot be put into the config that was last
    /// read is not passed over: the log says the two now differ.
    #[test]
    fn a_written_setting_that_cannot_be_noted_is_an_error() {
        let shipped = include_str!("../../../../resources/default-config.toml");
        let mut prefs = Preferences::new(FluxConfig::from_str_for_test(shipped).unwrap());
        prefs.watch_config(PathBuf::from("/nonexistent/flux.toml"), Instant::now());
        let fits = Change {
            setting: Setting::FontSize,
            value: Value::Float(16.0),
        };
        let ((), log) = logged(|| prefs.setting_was_written(&fits));
        assert!(log.is_empty(), "{log:?}");
        let wrong_kind = Change {
            setting: Setting::FontSize,
            value: Value::Text("large".into()),
        };
        let ((), log) = logged(|| prefs.setting_was_written(&wrong_kind));
        let errors = at(&log, log::Level::Error);
        assert_eq!(errors.len(), 2, "{log:?}");
        assert!(
            errors[1].starts_with("FontSize was written to the config file, but not noted"),
            "{errors:?}"
        );
    }
}
