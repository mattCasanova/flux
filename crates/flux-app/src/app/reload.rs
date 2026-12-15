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
use std::time::Instant;

use flux_renderer::NoticeTone;
use flux_types::ResolvedTheme;

use super::App;
use crate::watch::{ConfigRead, ConfigWatch};

impl App {
    /// Follow `config` (and the theme file it leads to) from now on.
    pub(crate) fn watch_config(&mut self, config: PathBuf) {
        self.watch = Some(ConfigWatch::new(
            config,
            self.config.clone(),
            self.theme_file(),
            Instant::now(),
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
            watch.wrote_config(|config| change.apply(config));
        }
    }

    /// The file the theme in use was read from, if it is the user's.
    fn theme_file(&self) -> Option<PathBuf> {
        self.themes.file_of(self.config.theme.name.as_deref()?)
    }

    /// Look at the followed files if it is time to, and take in what
    /// has changed: the config, the theme's own file, or both.
    pub(crate) fn poll_config(&mut self, now: Instant) {
        let Some(seen) = self.watch.as_mut().and_then(|watch| watch.look(now)) else {
            return;
        };
        let mut rest_changed = false;
        let mut theme_table_changed = false;
        match seen.config {
            None => {}
            // Read and refused: what is in force stays, and why is
            // said on screen.
            Some(ConfigRead::Refused(words)) => self.flash_notice(words, NoticeTone::Warning),
            Some(ConfigRead::Taken {
                theme,
                theme_changed,
                rest_changed: rest,
            }) => {
                // Only the theme is taken in; everything else waits
                // for the next launch.
                self.config.theme = *theme;
                // The theme named may live in another file now.
                let theme_file = self.theme_file();
                if let Some(watch) = &mut self.watch {
                    watch.follow_theme(theme_file);
                }
                theme_table_changed = theme_changed;
                rest_changed = rest;
            }
        }
        if theme_table_changed || seen.theme_file_changed {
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
        self.notices.drop_waiting_theme_faults();
        if !self.theme_problems.is_empty() {
            self.notices.drop_passing();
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
