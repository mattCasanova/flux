//! Changes to the config and to the theme in use, picked up while
//! Flux runs.
//!
//! Flux looks at the config file, and at the theme's own file when
//! the theme is the user's, about once a second (no file-watching
//! package: two `stat` calls are cheap and work everywhere). When
//! either has changed it is read again.
//!
//! The theme is applied to the running window, and so are the
//! settings the window can change as it runs (the ones on the
//! settings page: text size, font, line height, padding, sidebar).
//! A change to anything else is noticed and said, and takes effect
//! at the next launch.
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
use crate::config::FluxConfig;
use crate::watch::{ConfigRead, ConfigWatch};

/// Copy from `from` into `into` the settings a running window can
/// change: the ones `App::take_in_settings` then puts on screen.
fn live_settings(into: &mut FluxConfig, from: &FluxConfig) {
    into.font.size = from.font.size;
    into.font.family.clone_from(&from.font.family);
    into.font.line_height = from.font.line_height;
    into.window.padding_horizontal = from.window.padding_horizontal;
    into.window.padding_vertical = from.window.padding_vertical;
    into.sidebar.visible = from.sidebar.visible;
    into.sidebar.width = from.sidebar.width;
    into.sidebar.rail = from.sidebar.rail;
    into.sidebar.animate = from.sidebar.animate;
    into.session.restore = from.session.restore;
    into.input.color = from.input.color;
    into.cursor = from.cursor.clone();
    into.ui = from.ui.clone();
    into.scrollback.lines = from.scrollback.lines;
}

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
            watch.wrote_config(|config| {
                // Applied to the window before it was written; a
                // value of the wrong kind never gets this far, and
                // if one did, `apply` has logged it.
                let _applied = change.apply(config);
            });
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
        let mut theme_table_changed = false;
        // What a changed config says outside [theme]: (some of it
        // took effect now, some of it waits for the next launch).
        let mut rest = (false, false);
        match seen.config {
            None => {}
            // Read and refused: what is in force stays, and why is
            // said on screen.
            Some(ConfigRead::Refused(words)) => self.flash_notice(words, NoticeTone::Warning),
            Some(ConfigRead::Taken {
                config,
                before,
                theme_changed,
                rest_changed,
            }) => {
                self.config.theme = config.theme.clone();
                // The theme named may live in another file now.
                let theme_file = self.theme_file();
                if let Some(watch) = &mut self.watch {
                    watch.follow_theme(theme_file);
                }
                theme_table_changed = theme_changed;
                if rest_changed {
                    rest = self.take_in_settings(&config, &before);
                }
            }
        }
        if theme_table_changed || seen.theme_file_changed {
            self.retheme(true);
        }
        // After whatever the theme had to say, not over it.
        match rest {
            (_, true) => self.flash_after(
                "config saved — some changes take effect at the next launch".into(),
                NoticeTone::Info,
            ),
            (true, false) => self.flash_after("config applied".into(), NoticeTone::Info),
            (false, false) => {}
        }
    }

    /// Take in what a saved config says outside `[theme]`: `new` is
    /// the file now, `before` the file as last read. The settings the
    /// window can change as it runs — the ones on the settings page —
    /// take effect now. The rest (window size and title, key
    /// bindings, font weight and style, blocks) keep the values Flux
    /// started with until the next launch.
    ///
    /// A value Flux cannot draw with (a text size of zero, a font
    /// that is not installed) is not taken: what is in force stays,
    /// and the first such is said on screen.
    ///
    /// Returns (something took effect now, something in this save
    /// waits for the next launch).
    fn take_in_settings(&mut self, new: &FluxConfig, before: &FluxConfig) -> (bool, bool) {
        let old = self.config.clone();
        let (mut usable, mut refused) = new.usable_or(&old);
        self.keep_installed_fonts(&mut usable, &old, &mut refused);
        self.say_refused(&refused);

        live_settings(&mut self.config, &usable);
        let waits = self.waits_for_launch(before, &usable);
        let applied = self.config != old;

        self.show_font_change(&old);
        self.show_padding_change(&old);
        self.show_sidebar_change(&old);
        if self.config.input != old.input {
            self.update_input_display();
        }
        if self.config.cursor != old.cursor {
            self.apply_cursor_look();
        }
        if self.config.ui != old.ui {
            self.apply_ui_font();
        }
        if applied {
            // The settings page shows values; they may be new.
            self.refresh_settings();
            self.request_redraw();
        }
        (applied, waits)
    }

    /// A font `usable` newly names that is not installed is not
    /// taken: the one in `old` stays, and `refused` says so.
    fn keep_installed_fonts(
        &self,
        usable: &mut FluxConfig,
        old: &FluxConfig,
        refused: &mut Vec<String>,
    ) {
        if usable.font.family != old.font.family
            && self
                .renderer
                .as_ref()
                .is_some_and(|renderer| !renderer.has_font_family(&usable.font.family))
        {
            refused.push(format!(
                "no font named \"{}\" is installed; keeping {}",
                usable.font.family, old.font.family
            ));
            usable.font.family.clone_from(&old.font.family);
        }
        if usable.ui.font_family != old.ui.font_family
            && !usable.ui.font_family.trim().is_empty()
            && self
                .renderer
                .as_ref()
                .is_some_and(|renderer| !renderer.has_font_family(usable.ui.font_family.trim()))
        {
            refused.push(format!(
                "no font named \"{}\" is installed; the UI keeps its font",
                usable.ui.font_family
            ));
            usable.ui.font_family.clone_from(&old.ui.font_family);
        }
    }

    /// Log every value that was not taken, and say the first on
    /// screen.
    fn say_refused(&mut self, refused: &[String]) {
        let Some(first) = refused.first() else {
            return;
        };
        for line in refused {
            log::warn!("config: {line}");
        }
        let more = match refused.len() - 1 {
            0 => String::new(),
            n => format!(" (+{n} more in the log)"),
        };
        let line: String = first.chars().take(90).collect();
        self.flash_notice(format!("config: {line}{more}"), NoticeTone::Warning);
    }

    /// Whether something this save changed waits for the next
    /// launch: of what it changed, what is not a live setting.
    /// Compared between the file before and after (`usable`): a
    /// change taken in now is not said to wait, and a wait said at
    /// an earlier save is not said again. Asked once the live
    /// settings are in `self.config`.
    fn waits_for_launch(&self, before: &FluxConfig, usable: &FluxConfig) -> bool {
        let mut was = before.clone();
        live_settings(&mut was, usable);
        was.theme = usable.theme.clone();
        // What the window runs with: the live settings as just
        // taken, the rest as Flux started. A save that puts the
        // file back to that has nothing waiting.
        let mut running = self.config.clone();
        running.theme = usable.theme.clone();
        was != *usable && running != *usable
    }

    /// One font rebuild for whatever of size, family and line
    /// height changed from `old`. `set_font_size` does nothing when
    /// the window is already at that size (zoomed there by hand).
    fn show_font_change(&mut self, old: &FluxConfig) {
        let font_changed = self.config.font != old.font;
        #[expect(
            clippy::float_cmp,
            reason = "asks whether the size in the file is a different number from the one before and the one shown; nothing is computed"
        )]
        let size_changed =
            self.config.font.size != old.font.size && self.config.font.size != self.font_size;
        if size_changed {
            let size = self.config.font.size;
            self.set_font_size(size);
        } else if font_changed {
            self.refit_font();
        }
    }

    /// Hand the renderer the window's padding, if it changed from
    /// `old`.
    fn show_padding_change(&mut self, old: &FluxConfig) {
        let padding = (
            self.config.window.padding_horizontal,
            self.config.window.padding_vertical,
        );
        if padding != (old.window.padding_horizontal, old.window.padding_vertical)
            && let Some(mut renderer) = self.renderer.take()
        {
            self.configure_renderer(&mut renderer);
            self.renderer = Some(renderer);
        }
    }

    /// Lay the window out again if `[window]` or `[sidebar]` changed
    /// from `old`, the sidebar shown, hidden or made a rail as the
    /// file now says.
    fn show_sidebar_change(&mut self, old: &FluxConfig) {
        let sidebar_switched = self.config.sidebar.visible != old.sidebar.visible
            || self.config.sidebar.rail != old.sidebar.rail;
        if sidebar_switched {
            self.sidebar_visible = self.config.sidebar.visible;
            self.sidebar_rail = self.config.sidebar.rail;
            // A rail starts closed, and opens if the pointer is on it.
            self.rail = crate::rail::Reveal::closed(self.now());
        }
        if self.config.window != old.window || self.config.sidebar != old.sidebar {
            self.forget_sidebar();
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
        }
        if sidebar_switched {
            self.aim_rail();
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
        // The command line is painted in the theme's colors.
        self.painted_line = None;
        for (_, pane) in self.mux.all_panes_mut() {
            pane.terminal.set_theme(self.theme.clone());
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.set_clear_color(self.theme.background);
            renderer.set_ui_theme(self.theme.ui.clone());
        }
        // Chrome that is only redrawn when its content changes was
        // drawn in the old colors.
        self.forget_sidebar();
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
