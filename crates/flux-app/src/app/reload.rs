//! Changes to the config and to the theme in use, picked up while
//! Flux runs.
//!
//! Flux looks at the config file, and at the theme's own file when
//! the theme is the user's, about once a second (no file-watching
//! package: two `stat` calls are cheap and work everywhere). When
//! either has changed it is read again.
//!
//! For now only the theme is applied to the running window. A change
//! to any other setting is noticed and said, and takes effect at the
//! next launch.
//!
//! A file that does not parse changes nothing: what was in force
//! stays, the fault is said on screen, and the file is left exactly
//! as the user saved it (unlike at launch, a config with a mistake in
//! it is never backed up and reset here: it is being edited).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use flux_renderer::NoticeTone;
use flux_types::ResolvedTheme;

use super::App;
use crate::config::FluxConfig;

/// How often the files are looked at.
pub(crate) const POLL: Duration = Duration::from_secs(1);

/// What is known of a file without reading it: enough to tell that
/// it has changed. `None` for a file that is not there.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(file: &Path) -> Stamp {
    let about = std::fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// The files being followed, as last seen.
pub(crate) struct Watch {
    config: PathBuf,
    config_seen: Stamp,
    /// The theme's own file, when the theme in use is the user's.
    theme: Option<PathBuf>,
    theme_seen: Stamp,
    /// When to look next.
    pub(crate) due: Instant,
}

impl App {
    /// Follow `config` (and the theme file it leads to) from now on.
    pub(crate) fn watch_config(&mut self, config: PathBuf) {
        let theme = self.theme_file();
        self.watch = Some(Watch {
            config_seen: stamp(&config),
            theme_seen: theme.as_deref().and_then(stamp),
            config,
            theme,
            due: Instant::now() + POLL,
        });
    }

    /// The config file being followed, if one is.
    pub(crate) fn watched_config(&self) -> Option<&Path> {
        self.watch.as_ref().map(|watch| watch.config.as_path())
    }

    /// Flux itself has just written the config and already holds
    /// what it wrote: note the file as seen, so the next look does
    /// not take it for the user's edit, and follow the theme file
    /// the config now leads to.
    pub(crate) fn config_was_written(&mut self) {
        let theme = self.theme_file();
        if let Some(watch) = &mut self.watch {
            watch.config_seen = stamp(&watch.config);
            watch.theme_seen = theme.as_deref().and_then(stamp);
            watch.theme = theme;
        }
    }

    /// The file the theme in use was read from, if it is the user's.
    fn theme_file(&self) -> Option<PathBuf> {
        self.themes.file_of(self.config.theme.name.as_deref()?)
    }

    /// Look at the followed files if it is time to, and take in what
    /// has changed.
    pub(crate) fn poll_config(&mut self, now: Instant) {
        let Some(watch) = &mut self.watch else {
            return;
        };
        if now < watch.due {
            return;
        }
        watch.due = now + POLL;
        let config_now = stamp(&watch.config);
        let theme_now = watch.theme.as_deref().and_then(stamp);
        let config_changed = config_now != watch.config_seen;
        let theme_changed = theme_now != watch.theme_seen;
        watch.config_seen = config_now;
        watch.theme_seen = theme_now;

        if config_changed {
            let file = watch.config.clone();
            self.take_in_config(&file);
        } else if theme_changed {
            self.retheme(true);
        }
    }

    /// The config file changed: read it and apply what can be applied
    /// to a running window.
    fn take_in_config(&mut self, file: &Path) {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            // Gone, or mid-save: what is in force stays. A file that
            // comes back is seen as a change and read then.
            Err(e) => {
                log::warn!("config not re-read ({}): {e}", file.display());
                return;
            }
        };
        let new: FluxConfig = match toml::from_str(&text) {
            Ok(new) => new,
            Err(e) => {
                log::warn!("config not applied: {e}");
                let line = e
                    .span()
                    .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
                let why = e.message().lines().collect::<Vec<_>>().join(", ");
                let why: String = why.chars().take(70).collect();
                let text = match line {
                    Some(line) => format!("config not applied — line {line}: {why}"),
                    None => format!("config not applied — {why}"),
                };
                self.flash_notice(text, NoticeTone::Warning);
                return;
            }
        };

        // Everything but the theme waits for the next launch. Say so,
        // or an edit to the font size would seem to have been ignored.
        let rest_changed = {
            let mut old = self.config.clone();
            old.theme = new.theme.clone();
            format!("{old:?}") != format!("{new:?}")
        };
        let theme_changed = format!("{:?}", self.config.theme) != format!("{:?}", new.theme);
        self.config.theme = new.theme;
        // The theme named may live in another file now.
        let theme = self.theme_file();
        if let Some(watch) = &mut self.watch {
            watch.theme_seen = theme.as_deref().and_then(stamp);
            watch.theme = theme;
        }
        if theme_changed {
            self.retheme(!rest_changed);
        }
        if rest_changed {
            self.flash_notice(
                "config saved — changes outside [theme] take effect at the next launch".into(),
                NoticeTone::Info,
            );
        }
    }

    /// Work the colors out again from the config and the theme files
    /// and put them on screen. Faults in the theme are said; with
    /// none, and `confirm` set, a short word that it was applied.
    pub(crate) fn retheme(&mut self, confirm: bool) {
        let (theme, problems) = self.config.theme.resolve_with(&self.themes);
        self.theme_problems = problems;
        self.apply_theme(theme);
        if !self.theme_problems.is_empty() {
            // The latest state of the file is what matters: older
            // messages about it are dropped, not queued behind.
            self.flash_waiting.clear();
            self.flash = None;
            self.report_theme_problems();
        } else if confirm {
            let name = self
                .config
                .theme
                .name
                .clone()
                .unwrap_or_else(|| "colors from config.toml".into());
            self.flash_notice(format!("theme applied: {name}"), NoticeTone::Info);
        }
    }

    /// Put `theme` on screen: every pane's text, old output included,
    /// and all the chrome. Nothing else changes.
    pub(crate) fn apply_theme(&mut self, theme: ResolvedTheme) {
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        for (_, pane) in self.mux.all_panes_mut() {
            pane.terminal.set_theme(self.theme.clone());
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.set_clear_color(self.theme.background);
            renderer.set_ui_theme(self.theme.ui.clone());
        }
        // Chrome that is only redrawn when its content changes was
        // drawn in the old colors.
        self.last_sidebar = None;
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.refresh_overlay();
        if matches!(self.popup, super::PopupState::Search) {
            self.refresh_search_ui();
        }
        self.refresh_notice();
        self.request_redraw();
    }
}
