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
    /// The config as last read from the file: what the next reading
    /// is compared with, so that a setting changed once is reported
    /// once, not at every later save.
    config_read: FluxConfig,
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
            config_read: self.config.clone(),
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
        let config = self.config.clone();
        if let Some(watch) = &mut self.watch {
            watch.config_seen = stamp(&watch.config);
            watch.config_read.theme = config.theme;
            watch.theme_seen = theme.as_deref().and_then(stamp);
            watch.theme = theme;
        }
    }

    /// Flux has just written `change` to the config: note the file
    /// as seen, and that what was last read from it now holds the
    /// change too — the next save by the user must not report it.
    pub(crate) fn setting_was_written(&mut self, change: &crate::settings::Change) {
        if let Some(watch) = &mut self.watch {
            watch.config_seen = stamp(&watch.config);
            change.apply(&mut watch.config_read);
        }
    }

    /// The file the theme in use was read from, if it is the user's.
    fn theme_file(&self) -> Option<PathBuf> {
        self.themes.file_of(self.config.theme.name.as_deref()?)
    }

    /// Look at the followed files if it is time to, and take in what
    /// has changed: the config, the theme's own file, or both.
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
        let theme_file_changed = theme_now != watch.theme_seen;
        watch.theme_seen = theme_now;

        // What a changed config says about settings outside [theme].
        let mut rest_changed = false;
        let mut theme_table_changed = false;
        if config_changed {
            let file = watch.config.clone();
            match self.read_config(&file, config_now) {
                Read::Taken { rest, theme } => {
                    rest_changed = rest;
                    theme_table_changed = theme;
                }
                // Not read this time (gone, or caught mid-save): the
                // stamp is left as it was, so the next look tries again.
                Read::Later => {}
                // Read and refused: said on screen. Seen, so that it
                // is not said again every second.
                Read::Refused => {
                    if let Some(watch) = &mut self.watch {
                        watch.config_seen = config_now;
                    }
                }
            }
        }
        if theme_table_changed || theme_file_changed {
            self.retheme(true);
        }
        if rest_changed {
            // After whatever the theme had to say, not over it.
            self.flash_after(
                "config saved — changes outside [theme] take effect at the next launch".into(),
                NoticeTone::Info,
            );
        }
    }

    /// The config file changed: read it and take in its `[theme]`.
    /// `seen` is the stamp it had when the change was noticed.
    fn read_config(&mut self, file: &Path, seen: Stamp) -> Read {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            // Gone or unreadable: what is in force stays. Said once
            // in the log, not every second; when the file comes back
            // its stamp differs again and it is read.
            Err(e) => {
                log::warn!("config not re-read ({}): {e}", file.display());
                if let Some(watch) = &mut self.watch {
                    watch.config_seen = seen;
                }
                return Read::Later;
            }
        };
        // An editor that empties the file and then fills it can be
        // caught between the two. If the file moved while it was
        // being read, what was read may be half of it: wait.
        if stamp(file) != seen {
            return Read::Later;
        }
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
                return Read::Refused;
            }
        };

        let Some(watch) = &mut self.watch else {
            return Read::Later;
        };
        // Compared with the file as last read, by value: everything
        // but the theme waits for the next launch, and a setting
        // changed once is said once.
        let theme = watch.config_read.theme != new.theme;
        let rest = {
            let mut before = watch.config_read.clone();
            before.theme = new.theme.clone();
            before != new
        };
        watch.config_seen = seen;
        watch.config_read = new.clone();
        self.config.theme = new.theme;
        // The theme named may live in another file now.
        let theme_file = self.theme_file();
        if let Some(watch) = &mut self.watch {
            watch.theme_seen = theme_file.as_deref().and_then(stamp);
            watch.theme = theme_file;
        }
        Read::Taken { rest, theme }
    }

    /// Work the colors out again from the config and the theme files
    /// and put them on screen. Faults in the theme are said; with
    /// none, `confirm` set, and something on screen in fact changed,
    /// a short word that it was applied.
    ///
    /// While the theme picker is open the window shows a preview, not
    /// the theme in force. The new colors then go to what the picker
    /// puts back on Esc, and the picker's list is read again, so that
    /// neither Esc nor Enter can bring back colors from before the
    /// file changed.
    pub(crate) fn retheme(&mut self, confirm: bool) {
        let (theme, problems) = self.config.theme.resolve_with(&self.themes);
        let policy = self.alt_bg_policy();
        let policy_changed = self
            .renderer
            .as_ref()
            .is_some_and(|renderer| renderer.alt_bg_policy() != policy);
        if let Some(renderer) = &mut self.renderer {
            renderer.set_alt_bg_policy(policy);
        }

        if self.theme_before_pick.is_some() {
            // Faults found now are said when the picker closes: they
            // would be lost on screen behind it.
            self.theme_faults_unsaid = problems != self.theme_problems && !problems.is_empty();
            self.theme_before_pick = Some((theme, problems));
            self.theme_picker
                .reload(&self.themes, self.config.theme.name.as_deref());
            self.preview_picked_theme();
            if policy_changed {
                // The preview may be the same theme as before, in
                // which case nothing above drew anything.
                self.update_display();
                self.request_redraw();
            }
            return;
        }

        let changed = theme != self.theme || problems != self.theme_problems || policy_changed;
        self.theme_problems = problems;
        self.apply_theme(theme);
        if policy_changed {
            // `apply_theme` does nothing for an unchanged theme, and
            // the padding is only worked out when a pane is drawn.
            self.update_display();
            self.request_redraw();
        }
        // The latest state of the files is what matters: an older
        // message about the theme's faults, shown or waiting, is out
        // of date. Other messages waiting keep their turn.
        self.flash_waiting
            .retain(|(_, _, theme_fault)| !theme_fault);
        if !self.theme_problems.is_empty() {
            self.flash = None;
            self.report_theme_problems();
        } else if confirm && changed {
            let name = self
                .config
                .theme
                .name
                .clone()
                .unwrap_or_else(|| "colors from config.toml".into());
            self.flash_notice(format!("theme applied: {name}"), NoticeTone::Info);
        }
    }

    /// Look at the followed files now, whatever the time.
    pub(crate) fn poll_config_now(&mut self) {
        let now = Instant::now();
        if let Some(watch) = &mut self.watch {
            watch.due = now;
        }
        self.poll_config(now);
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

/// What came of reading a changed config.
enum Read {
    /// Read and taken in: whether settings outside `[theme]` differ
    /// from the last reading, and whether `[theme]` does.
    Taken { rest: bool, theme: bool },
    /// Could not be read whole just now; try at the next look.
    Later,
    /// Read, and it does not parse. Said on screen.
    Refused,
}
