//! The `[theme]` table of the config, and the colors it resolves to.

use serde::Deserialize;

/// `[theme]`: which theme is in use, and the older color keys.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub struct ThemeConfig {
    /// The theme in use: a built-in one, or a file in the themes folder.
    ///
    /// Themes live in `flux-theme`. When set, colors come from that
    /// theme alone and the color keys below are ignored.
    #[serde(default)]
    pub name: Option<String>,
    /// Colors set here, in the config, are the older way: they apply
    /// only while `name` is unset, over Tokyo Night Storm.
    #[serde(default)]
    pub background: Option<String>,
    /// Text color, as `#rrggbb`, or unset while `name` is unset.
    #[serde(default)]
    pub foreground: Option<String>,
    /// Padding color while an alt-screen program (vim, Claude Code)
    /// runs: "sync" adopts the program's background so its colorscheme
    /// fills edge-to-edge (default); "theme" pins to `background`
    /// above; any "#rrggbb" pins to that color.
    #[serde(default)]
    pub alt_screen_background: Option<String>,
    /// Draw bold text in the bright variant of its color (bold blue in bright blue).
    ///
    /// As iTerm and Terminal.app do. On unless set to false. Applies
    /// with any theme.
    #[serde(default)]
    pub bold_is_bright: Option<bool>,
    /// Terminal color, as `#rrggbb`, or unset.
    ///
    /// Set here in the older way. Used only while `name` is unset;
    /// an unset key keeps the built-in Tokyo Night Storm value.
    #[serde(default)]
    pub black: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub red: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub green: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub yellow: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub blue: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub magenta: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub cyan: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub white: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_black: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_red: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_green: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_yellow: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_blue: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_magenta: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_cyan: Option<String>,
    /// The same as `black`: `#rrggbb`, or unset.
    #[serde(default)]
    pub bright_white: Option<String>,
    /// Cursor color; defaults to `foreground`.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Header tint for completed commands in the semantic stream (prompt + echo rows).
    ///
    /// Derived from `background` when unset.
    #[serde(default)]
    pub block_header: Option<String>,
    /// `[theme.ui]`: chrome color overrides by slot name.
    ///
    /// Names such as accent, divider, selection, `tab_bg` (see
    /// default-config.toml for the full list). Every slot has a
    /// derived default; unknown names and bad hex values warn and
    /// are ignored.
    #[serde(default)]
    pub ui: std::collections::HashMap<String, String>,
}

impl ThemeConfig {
    /// The theme to use, and what went wrong on the way, one line
    /// each, for the screen.
    ///
    /// With `name` set, that theme and nothing from this table's
    /// color keys. A named theme that cannot be loaded is reported
    /// and the default theme is used. With `name` unset, the colors
    /// in this table over the default, as before themes had files.
    #[must_use]
    pub fn resolve_with(
        &self,
        themes: &flux_theme::Themes,
    ) -> (flux_types::ResolvedTheme, Vec<String>) {
        let (mut theme, problems) = self.colors_with(themes);
        // Not a color, and not the theme's to say: it goes with
        // whichever theme is in use.
        theme.bold_is_bright = self.bold_is_bright.unwrap_or(true);
        (theme, problems)
    }

    /// The colors alone: from the named theme, or from the keys here.
    fn colors_with(&self, themes: &flux_theme::Themes) -> (flux_types::ResolvedTheme, Vec<String>) {
        let Some(name) = &self.name else {
            return (self.resolve(), Vec::new());
        };
        let mut problems = Vec::new();
        let theme = match themes.load(name) {
            Ok(loaded) => {
                problems.extend(
                    loaded
                        .problems
                        .into_iter()
                        .map(|problem| format!("theme {name}: {problem}")),
                );
                // A built-in name wins over the user's file of that
                // name, which is then neither used nor followed: said
                // at each start and reload while it is so.
                if let Some(file) = themes.hidden_file(name) {
                    problems.push(format!(
                        "your {file} is not used: a built-in theme has its name. Rename it to use it"
                    ));
                }
                loaded.theme
            }
            Err(e) => {
                // The cause first and alone: the notice has one line.
                // That the default theme is used instead can be seen.
                // Quietly here: this also runs before the user's
                // themes folder is known. Whoever reports `problems`
                // logs the fault.
                log::debug!(
                    "theme {name:?} not loaded; using {}",
                    flux_theme::DEFAULT_THEME
                );
                problems.push(format!("{e:#}"));
                flux_types::ResolvedTheme::default()
            }
        };
        if self.sets_colors() {
            // Not a fault, but a surprise if unsaid: the user may be
            // editing colors that no longer do anything.
            log::info!(
                "[theme] names {name:?}; the color keys in config.toml are not used. \
                 Move them into a theme file to keep them."
            );
        }
        (theme, problems)
    }

    /// True when this table sets any color itself.
    pub(crate) fn sets_colors(&self) -> bool {
        self.background.is_some()
            || self.foreground.is_some()
            || self.cursor.is_some()
            || self.block_header.is_some()
            || !self.ui.is_empty()
            || self.ansi_keys().iter().any(|(color, _)| color.is_some())
    }

    /// The sixteen terminal colors as set here, each with its key,
    /// in the order the terminal numbers them.
    const fn ansi_keys(&self) -> [(&Option<String>, &'static str); 16] {
        [
            (&self.black, "black"),
            (&self.red, "red"),
            (&self.green, "green"),
            (&self.yellow, "yellow"),
            (&self.blue, "blue"),
            (&self.magenta, "magenta"),
            (&self.cyan, "cyan"),
            (&self.white, "white"),
            (&self.bright_black, "bright_black"),
            (&self.bright_red, "bright_red"),
            (&self.bright_green, "bright_green"),
            (&self.bright_yellow, "bright_yellow"),
            (&self.bright_blue, "bright_blue"),
            (&self.bright_magenta, "bright_magenta"),
            (&self.bright_cyan, "bright_cyan"),
            (&self.bright_white, "bright_white"),
        ]
    }

    /// The colors set in this table, over Tokyo Night Storm: the way
    /// colors were chosen before themes had files. Invalid hex values
    /// warn and keep the built-in default for that slot.
    pub(crate) fn resolve(&self) -> flux_types::ResolvedTheme {
        use flux_types::Color;
        fn apply(slot: &mut Color, value: Option<&str>, key: &str) {
            let Some(hex) = value else { return };
            match Color::from_hex(hex) {
                Some(color) => *slot = color,
                None => log::warn!("invalid [theme] {key} = {hex:?}; keeping default"),
            }
        }

        let mut theme = flux_types::ResolvedTheme::default();

        apply(
            &mut theme.background,
            self.background.as_deref(),
            "background",
        );
        apply(
            &mut theme.foreground,
            self.foreground.as_deref(),
            "foreground",
        );
        // Cursor follows foreground unless explicitly set.
        theme.cursor = theme.foreground;
        apply(&mut theme.cursor, self.cursor.as_deref(), "cursor");

        for (slot, (value, key)) in theme.ansi.iter_mut().zip(self.ansi_keys()) {
            apply(slot, value.as_deref(), key);
        }

        // Block colors follow the (possibly overridden) base colors,
        // then an explicit header tint wins; the failed tint is
        // rederived from whichever header color ended up in force.
        theme.rederive_block_colors();
        apply(
            &mut theme.block_header,
            self.block_header.as_deref(),
            "block_header",
        );
        theme.block_failed =
            flux_types::ResolvedTheme::derive_block_failed(theme.block_header, theme.ansi(1));

        // Chrome palette: derive from the final base colors, then let
        // [theme.ui] override individual slots.
        theme.rederive_ui();
        // By name, so the warnings come in the same order each run.
        let mut ui: Vec<(&String, &String)> = self.ui.iter().collect();
        ui.sort_unstable();
        for (name, hex) in ui {
            match Color::from_hex(hex) {
                Some(color) => {
                    if !theme.ui.set_by_name(name, color) {
                        log::warn!("unknown [theme.ui] key {name:?}; ignoring");
                    }
                }
                None => log::warn!("invalid [theme.ui] {name} = {hex:?}; keeping default"),
            }
        }
        theme.ui.follow(|name| self.ui.contains_key(name));

        theme
    }
}
