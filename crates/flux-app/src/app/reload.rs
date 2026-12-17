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
//! settings page: text size, font, line height, padding, sidebar;
//! the tint while scrolled up; and the footer strip).
//! A change to anything else is noticed and said, and takes effect
//! at the next launch.
//!
//! A file that does not parse changes nothing: what was in force
//! stays, the fault is said on screen, and the file is left exactly
//! as the user saved it (unlike at launch, a config with a mistake in
//! it is never backed up and reset here: it is being edited).

use std::time::Instant;

use flux_renderer::NoticeTone;
use flux_types::ResolvedTheme;

use super::App;
use crate::config::FluxConfig;
use crate::watch::ConfigRead;

/// Copy from `from` into `into` the settings a running window can
/// change: the ones `App::take_in_settings` then puts on screen.
fn live_settings(into: &mut FluxConfig, from: &FluxConfig) {
    into.font.size = from.font.size;
    into.font.family.clone_from(&from.font.family);
    into.font.line_height = from.font.line_height;
    into.window.padding_horizontal = from.window.padding_horizontal;
    into.window.padding_vertical = from.window.padding_vertical;
    into.window
        .confirm_quit
        .clone_from(&from.window.confirm_quit);
    into.sidebar.visible = from.sidebar.visible;
    into.sidebar.width = from.sidebar.width;
    into.sidebar.rail = from.sidebar.rail;
    into.sidebar.animate = from.sidebar.animate;
    into.session.restore = from.session.restore;
    into.input.color = from.input.color;
    into.completion.show_hidden = from.completion.show_hidden;
    into.cursor = from.cursor.clone();
    into.ui = from.ui.clone();
    into.scrollback.lines = from.scrollback.lines;
    into.scrollback
        .scrolled_background
        .clone_from(&from.scrollback.scrolled_background);
    into.terminal = from.terminal.clone();
    into.footer = from.footer.clone();
}

/// Say in the log what a save did to `[accessibility] enabled`: it is
/// read only at launch, and nothing on screen shows it. `before` is
/// the file as last read, `saved` as now, `running` what Flux runs
/// with.
fn say_accessibility_change(before: &FluxConfig, saved: &FluxConfig, running: &FluxConfig) {
    let now = saved.accessibility.enabled;
    if now == before.accessibility.enabled {
        return;
    }
    if now == running.accessibility.enabled {
        log::info!("config: [accessibility] enabled = {now} again, as this run has it");
    } else {
        log::info!(
            "config: [accessibility] enabled = {now} takes effect at the next launch; this run keeps enabled = {}",
            running.accessibility.enabled
        );
    }
}

impl super::Preferences {
    /// Whether something this save changed waits for the next
    /// launch: of what it changed, what is not a live setting.
    /// Compared between the file before and after (`usable`): a
    /// change taken in now is not said to wait, and a wait said at
    /// an earlier save is not said again. Asked once the live
    /// settings are in `self.config`.
    pub(crate) fn waits_for_launch(&self, before: &FluxConfig, usable: &FluxConfig) -> bool {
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
}

impl App {
    /// Look at the followed files if it is time to, and take in what
    /// has changed: the config, the theme's own file, or both.
    pub(crate) fn poll_config(&mut self, now: Instant) {
        let Some(seen) = self.prefs.watch.as_mut().and_then(|watch| watch.look(now)) else {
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
                self.prefs.config.theme = config.theme.clone();
                // The theme named may live in another file now.
                let theme_file = self.prefs.theme_file();
                if let Some(watch) = &mut self.prefs.watch {
                    watch.follow_theme(theme_file);
                }
                theme_table_changed = theme_changed;
                if rest_changed {
                    rest = self.take_in_settings(&config, &before);
                }
                self.use_terminal_font_if_installed_since();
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
    /// bindings, font weight and style, blocks, accessibility) keep
    /// the values Flux started with until the next launch.
    ///
    /// A value Flux cannot draw with (a text size of zero, a font
    /// that is not installed) is not taken: what is in force stays,
    /// and the first such is said on screen.
    ///
    /// Returns (something took effect now, something in this save
    /// waits for the next launch).
    fn take_in_settings(&mut self, new: &FluxConfig, before: &FluxConfig) -> (bool, bool) {
        let old = self.prefs.config.clone();
        let (mut usable, mut refused) = new.usable_or(&old);
        self.keep_installed_fonts(&mut usable, &old, &mut refused);
        self.say_refused(&refused);

        live_settings(&mut self.prefs.config, &usable);
        let waits = self.prefs.waits_for_launch(before, &usable);
        say_accessibility_change(before, &usable, &self.prefs.config);
        let applied = self.prefs.config != old;

        self.show_font_change(&old);
        self.show_padding_change(&old);
        self.show_sidebar_change(&old);
        self.show_scrolled_change(&old);
        self.show_footer_change(&old);
        if self.prefs.config.input != old.input {
            self.update_input_display();
        }
        if self.prefs.config.cursor != old.cursor {
            self.apply_cursor_look();
        }
        if self.prefs.config.ui != old.ui {
            self.apply_ui_font();
        }
        if applied {
            // The settings page shows values; they may be new.
            self.refresh_settings();
            self.view.request_redraw();
        }
        (applied, waits)
    }

    /// A font `usable` newly names that is not installed is not
    /// taken: the one in `old` stays, and `refused` says so.
    ///
    /// The system's fonts are read again for a name that was not
    /// there at launch, so a font installed since is found. What the
    /// text stays in is the font it is drawn in now, which is not the
    /// one `old` names when that one is missing too.
    fn keep_installed_fonts(
        &mut self,
        usable: &mut FluxConfig,
        old: &FluxConfig,
        refused: &mut Vec<String>,
    ) {
        if usable.font.family != old.font.family
            && self
                .view
                .renderer
                .as_mut()
                .is_some_and(|renderer| !renderer.find_font_family(&usable.font.family))
        {
            let drawn_in = self
                .terminal_family_in_its_place()
                .unwrap_or_else(|| old.font.family.clone());
            refused.push(format!(
                "no font named \"{}\" is installed; keeping {drawn_in}",
                usable.font.family
            ));
            usable.font.family.clone_from(&old.font.family);
        }
        if usable.ui.font_family != old.ui.font_family
            && !usable.ui.font_family.trim().is_empty()
            && self
                .view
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

    /// The terminal font the config names was not installed, and the
    /// text is in another: if it has been installed since, draw in
    /// it. Asked each time the config file is read, which is when the
    /// user says to look again; it reads the system's fonts, so it is
    /// not asked more often.
    fn use_terminal_font_if_installed_since(&mut self) {
        if self.terminal_family_in_its_place().is_none() {
            return;
        }
        let family = self.prefs.config.font.family.clone();
        let found = self
            .view
            .renderer
            .as_mut()
            .is_some_and(|renderer| renderer.find_font_family(&family));
        if found {
            log::info!("config: the font \"{family}\" is installed now; the terminal uses it");
            self.refit_font();
            self.refresh_settings();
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

    /// One font rebuild for whatever of size, family and line
    /// height changed from `old`. `set_font_size` does nothing when
    /// the window is already at that size (zoomed there by hand).
    fn show_font_change(&mut self, old: &FluxConfig) {
        let font_changed = self.prefs.config.font != old.font;
        #[expect(
            clippy::float_cmp,
            reason = "asks whether the size in the file is a different number from the one before and the one shown; nothing is computed"
        )]
        let size_changed = self.prefs.config.font.size != old.font.size
            && self.prefs.config.font.size != self.view.font_size;
        if size_changed {
            let size = self.prefs.config.font.size;
            self.set_font_size(size);
        } else if font_changed {
            self.refit_font();
        }
    }

    /// Hand the renderer the tint while scrolled up, if `[scrollback]
    /// scrolled_background` changed from `old`; a new value that is
    /// no color is warned of here, once.
    fn show_scrolled_change(&mut self, old: &FluxConfig) {
        let scrollback = &self.prefs.config.scrollback;
        if scrollback.scrolled_background == old.scrollback.scrolled_background {
            return;
        }
        scrollback.say_if_neither();
        if let Some(renderer) = &mut self.view.renderer {
            self.prefs.show_colors(renderer);
        }
        // The padding is worked out when a pane is drawn.
        self.update_display();
    }

    /// Hand the renderer the window's padding, if it changed from
    /// `old`.
    fn show_padding_change(&mut self, old: &FluxConfig) {
        let padding = (
            self.prefs.config.window.padding_horizontal,
            self.prefs.config.window.padding_vertical,
        );
        if padding != (old.window.padding_horizontal, old.window.padding_vertical)
            && let Some(mut renderer) = self.view.renderer.take()
        {
            self.configure_renderer(&mut renderer);
            self.view.renderer = Some(renderer);
        }
    }

    /// Lay the window out again if `[window]` or `[sidebar]` changed
    /// from `old`, the sidebar shown, hidden or made a rail as the
    /// file now says. An open overlay is laid out again with it: the
    /// plus's menu closes if there is no plus left to hang from. A
    /// name being typed goes as `naming_after_reload` says.
    fn show_sidebar_change(&mut self, old: &FluxConfig) {
        let sidebar_switched = self.prefs.config.sidebar.visible != old.sidebar.visible
            || self.prefs.config.sidebar.rail != old.sidebar.rail;
        if sidebar_switched {
            self.sidebar.visible = self.prefs.config.sidebar.visible;
            self.sidebar.as_rail = self.prefs.config.sidebar.rail;
            // A rail starts closed, and opens if the pointer is on it.
            self.sidebar.rail = crate::rail::Reveal::closed(self.now());
        }
        if self.prefs.config.window != old.window || self.prefs.config.sidebar != old.sidebar {
            self.sidebar.forget();
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
            self.refresh_overlay();
        }
        if sidebar_switched {
            self.naming_after_reload(self.prefs.config.sidebar.rail && !old.sidebar.rail);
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
        let (theme, problems) = self.prefs.config.theme.resolve_with(&self.prefs.themes);
        let policy = self.prefs.alt_bg_policy();
        let policy_changed = self
            .view
            .renderer
            .as_ref()
            .is_some_and(|renderer| renderer.alt_bg_policy() != policy);
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_alt_bg_policy(policy);
        }

        if self.overlays.theme_before_pick.is_some() {
            // Faults found now are said when the picker closes: they
            // would be lost on screen behind it.
            self.overlays.theme_faults_unsaid =
                problems != self.prefs.theme_problems && !problems.is_empty();
            self.overlays.theme_before_pick = Some((theme, problems));
            self.overlays
                .theme_picker
                .reload(&self.prefs.themes, self.prefs.config.theme.name.as_deref());
            self.preview_picked_theme();
            if policy_changed {
                // The preview may be the same theme as before, in
                // which case nothing above drew anything.
                self.update_display();
                self.view.request_redraw();
            }
            return;
        }

        let changed =
            theme != self.prefs.theme || problems != self.prefs.theme_problems || policy_changed;
        self.prefs.theme_problems = problems;
        self.apply_theme(theme);
        if policy_changed {
            // `apply_theme` does nothing for an unchanged theme, and
            // the padding is only worked out when a pane is drawn.
            self.update_display();
            self.view.request_redraw();
        }
        // The latest state of the files is what matters: an older
        // message about the theme's faults, shown or waiting, is out
        // of date. Other messages waiting keep their turn.
        self.notices.drop_waiting_theme_faults();
        if !self.prefs.theme_problems.is_empty() {
            self.notices.drop_passing();
            self.report_theme_problems();
        } else if confirm && changed {
            let name = self
                .prefs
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
        let now = self.now();
        if let Some(watch) = &mut self.prefs.watch {
            watch.due = now;
        }
        self.poll_config(now);
    }

    /// Put `theme` on screen: every pane's text, old output included,
    /// and all the chrome. Nothing else changes.
    pub(crate) fn apply_theme(&mut self, theme: ResolvedTheme) {
        if theme == self.prefs.theme {
            return;
        }
        self.prefs.theme = theme;
        // The command line is painted in the theme's colors.
        self.typing.painted_line = None;
        for (_, pane) in self.term.mux.all_panes_mut() {
            pane.terminal.set_theme(self.prefs.theme.clone());
        }
        if let Some(renderer) = &mut self.view.renderer {
            self.prefs.show_colors(renderer);
        }
        // Chrome that is only redrawn when its content changes was
        // drawn in the old colors.
        self.sidebar.forget();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.refresh_overlay();
        if matches!(self.overlays.popup, super::PopupState::Search) {
            self.refresh_search_ui();
        }
        self.refresh_notice();
        self.view.request_redraw();
    }
}
