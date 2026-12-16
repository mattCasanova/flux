//! Configuration loading.
//!
//! On first run, generates a default config from resources/default-config.toml,
//! which names the default theme (colors live in theme files; see `theme.rs`).
//! Optional keys additionally have code-side defaults (`ResolvedTheme`,
//! `ScrollbackConfig`) so configs written before those keys existed keep
//! parsing — keep the two in sync when either changes.
//! If the config is corrupted or missing required fields, back it up and reset.

use anyhow::Result;
use serde::Deserialize;
use std::path::Path;

use crate::platform;

/// The default config file — compiled in from resources/default-config.toml.
/// This is the single source of truth for all default values.
const DEFAULT_CONFIG_TOML: &str = include_str!("../../../resources/default-config.toml");

/// The config schema version the running binary understands.
///
/// Bumped any time `FluxConfig` grows a field that the old defaults
/// can't reasonably auto-fill. F2 (Phase 1) introduces actual
/// migration logic keyed off this number; R2 only lays the
/// scaffolding so the field is parsed and a default exists for
/// pre-versioned configs.
pub(crate) const CURRENT_CONFIG_VERSION: u32 = 1;

const fn default_version() -> u32 {
    // Pre-R2 configs have no `version` field. Treat them as v1 —
    // they parsed fine against the v0.1 schema, so nothing has
    // diverged yet.
    CURRENT_CONFIG_VERSION
}

/// The numbers Flux can draw with: outside these a setting is not
/// taken, at launch or when the file is saved. Wider than what the
/// settings page steps through, which keeps to sensible values.
const FONT_SIZE: (f32, f32) = (4.0, 200.0);
const LINE_HEIGHT: (f32, f32) = (0.5, 4.0);
/// The UI is laid out to be read at about 13 points; far from that
/// its rows no longer fit the title bar or the sidebar.
const UI_FONT_SIZE_RANGE: (f32, f32) = (9.0, 24.0);
const PADDING: (f32, f32) = (0.0, 400.0);
const SIDEBAR_WIDTH: (f32, f32) = (60.0, 2000.0);
const SCROLLBACK_MOST: usize = 10_000_000;
/// The window's starting width and height, in points.
const WINDOW_SIDE: (u32, u32) = (200, 16_000);

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub(crate) struct FluxConfig {
    /// Config schema version. See `CURRENT_CONFIG_VERSION`.
    #[serde(default = "default_version")]
    pub version: u32,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub theme: ThemeConfig,
    /// Additive section: serde-defaulted so configs written before it
    /// existed still parse (the additive-field pattern from R2; real
    /// migrations land in F2). Defaults here must match
    /// resources/default-config.toml.
    #[serde(default)]
    pub scrollback: ScrollbackConfig,
    /// Additive section (v0.3a semantic stream). Serde-defaulted for
    /// the same reason as `scrollback`.
    #[serde(default)]
    pub blocks: BlocksConfig,
    /// `[sidebar]` — the left tab panel.
    #[serde(default)]
    pub sidebar: SidebarConfig,
    /// `[session]` — what carries over from one run to the next.
    #[serde(default)]
    pub session: SessionConfig,
    /// `[input]` — the box commands are typed in.
    #[serde(default)]
    pub input: InputConfig,
    /// `[cursor]` — the text cursor's shape, and whether it blinks.
    #[serde(default)]
    pub cursor: CursorConfig,
    /// `[ui]` — the font of Flux's own screens (sidebar, settings,
    /// panels), apart from the terminal's.
    #[serde(default)]
    pub ui: UiConfig,
    /// `[keys]` — action name → chord string overrides (F15). See
    /// `keys.rs` for names and syntax; unset actions keep defaults.
    #[serde(default)]
    pub keys: std::collections::HashMap<String, String>,
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct BlocksConfig {
    /// Master switch for the semantic stream: hide the shell's live
    /// prompt (Flux's input bar is the prompt), tint completed
    /// commands' header rows, mark failures. Needs shell integration;
    /// without it the stream is classic either way.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

const fn default_true() -> bool {
    true
}

/// The size, in points, the UI is drawn at when nothing says
/// otherwise: the size of a row's main text. Every other size in the
/// UI (titles, small print, rows, icons, corners) is in proportion.
pub(crate) const UI_FONT_SIZE: f32 = 13.0;

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub(crate) struct UiConfig {
    /// The size of the UI's main text, in points.
    #[serde(default = "default_ui_font_size")]
    pub font_size: f32,
    /// The UI's font. Empty for the system's own.
    #[serde(default)]
    pub font_family: String,
}

const fn default_ui_font_size() -> f32 {
    UI_FONT_SIZE
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            font_size: UI_FONT_SIZE,
            font_family: String::new(),
        }
    }
}

impl UiConfig {
    /// How much larger than its designed size the UI is drawn.
    pub(crate) fn zoom(&self) -> f32 {
        self.font_size / UI_FONT_SIZE
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct CursorConfig {
    /// `"block"` or `"underline"`.
    #[serde(default = "default_cursor_style")]
    pub style: String,
    /// Blink, about once a second. Off by default: a cursor that
    /// stays put is easier to find, and nothing is redrawn while the
    /// window is idle.
    #[serde(default)]
    pub blink: bool,
}

fn default_cursor_style() -> String {
    "block".into()
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            style: default_cursor_style(),
            blink: false,
        }
    }
}

impl CursorConfig {
    /// The style as the renderer knows it. A style that is neither
    /// is refused before it gets here (see `FluxConfig::usable_or`).
    pub(crate) fn look(&self) -> flux_renderer::CursorStyle {
        match self.style.as_str() {
            "underline" => flux_renderer::CursorStyle::Underline,
            _ => flux_renderer::CursorStyle::Block,
        }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct InputConfig {
    /// Color the command line as it is typed: commands, options,
    /// strings, paths that exist.
    #[serde(default = "default_true")]
    pub color: bool,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { color: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct SessionConfig {
    /// Reopen the last session's tabs and splits, in their folders,
    /// at launch.
    #[serde(default = "default_true")]
    pub restore: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self { restore: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub(crate) struct SidebarConfig {
    /// Start with the sidebar shown. Cmd+B toggles it live.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Sidebar width in logical pixels.
    #[serde(default = "default_sidebar_width")]
    pub width: f32,
    /// Show the sidebar as a rail of icons. It opens to its full
    /// width over the panes while the pointer is on it.
    #[serde(default)]
    pub rail: bool,
    /// Slide the rail open and closed. `false` makes it jump.
    #[serde(default = "default_true")]
    pub animate: bool,
}

const fn default_sidebar_width() -> f32 {
    230.0
}

impl Default for SidebarConfig {
    fn default() -> Self {
        Self {
            visible: true,
            width: default_sidebar_width(),
            rail: false,
            animate: true,
        }
    }
}

impl Default for BlocksConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct ScrollbackConfig {
    /// Scrollback capacity in lines. 0 disables history entirely.
    #[serde(default = "default_scrollback_lines")]
    pub lines: usize,
    /// Optional "#rrggbb" padding tint shown while scrolled up into
    /// history — a quiet visual cue that you're not at the live tail.
    /// Unset = padding never changes.
    #[serde(default)]
    pub scrolled_background: Option<String>,
}

const fn default_scrollback_lines() -> usize {
    10_000
}

impl Default for ScrollbackConfig {
    fn default() -> Self {
        Self {
            lines: default_scrollback_lines(),
            scrolled_background: None,
        }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub(crate) struct FontConfig {
    pub family: String,
    pub size: f32,
    pub weight: String,
    pub style: String,
    pub line_height: f32,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub(crate) struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub padding_horizontal: f32,
    pub padding_vertical: f32,
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct ThemeConfig {
    /// The theme in use: a built-in one, or a file in the themes
    /// folder (see `theme.rs`). When set, colors come from that theme
    /// alone and the color keys below are ignored.
    #[serde(default)]
    pub name: Option<String>,
    /// Colors set here, in the config, are the older way: they apply
    /// only while `name` is unset, over Tokyo Night Storm.
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub foreground: Option<String>,
    /// Padding color while an alt-screen program (vim, Claude Code)
    /// runs: "sync" adopts the program's background so its colorscheme
    /// fills edge-to-edge (default); "theme" pins to `background`
    /// above; any "#rrggbb" pins to that color.
    #[serde(default)]
    pub alt_screen_background: Option<String>,
    /// Draw bold text in the bright variant of its color (bold blue
    /// in bright blue), as iTerm and Terminal.app do. On unless set
    /// to false. Applies with any theme.
    #[serde(default)]
    pub bold_is_bright: Option<bool>,
    /// The sixteen colors, set here in the older way ("#rrggbb"):
    /// used only while `name` is unset; unset keys keep the built-in
    /// Tokyo Night Storm values.
    #[serde(default)]
    pub black: Option<String>,
    #[serde(default)]
    pub red: Option<String>,
    #[serde(default)]
    pub green: Option<String>,
    #[serde(default)]
    pub yellow: Option<String>,
    #[serde(default)]
    pub blue: Option<String>,
    #[serde(default)]
    pub magenta: Option<String>,
    #[serde(default)]
    pub cyan: Option<String>,
    #[serde(default)]
    pub white: Option<String>,
    #[serde(default)]
    pub bright_black: Option<String>,
    #[serde(default)]
    pub bright_red: Option<String>,
    #[serde(default)]
    pub bright_green: Option<String>,
    #[serde(default)]
    pub bright_yellow: Option<String>,
    #[serde(default)]
    pub bright_blue: Option<String>,
    #[serde(default)]
    pub bright_magenta: Option<String>,
    #[serde(default)]
    pub bright_cyan: Option<String>,
    #[serde(default)]
    pub bright_white: Option<String>,
    /// Cursor color; defaults to `foreground`.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Header tint for completed commands in the semantic stream
    /// (prompt + echo rows). Derived from `background` when unset.
    #[serde(default)]
    pub block_header: Option<String>,
    /// `[theme.ui]` — chrome color overrides by slot name (accent,
    /// divider, selection, `tab_bg`, …; see default-config.toml for the
    /// full list). Every slot has a derived default; unknown names and
    /// bad hex values warn and are ignored.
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
    pub(crate) fn resolve_with(
        &self,
        themes: &crate::theme::Themes,
    ) -> (flux_types::ResolvedTheme, Vec<String>) {
        let (mut theme, problems) = self.colors_with(themes);
        // Not a color, and not the theme's to say: it goes with
        // whichever theme is in use.
        theme.bold_is_bright = self.bold_is_bright.unwrap_or(true);
        (theme, problems)
    }

    /// The colors alone: from the named theme, or from the keys here.
    fn colors_with(
        &self,
        themes: &crate::theme::Themes,
    ) -> (flux_types::ResolvedTheme, Vec<String>) {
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
                    crate::theme::DEFAULT_THEME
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
        for (name, hex) in &self.ui {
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

impl FluxConfig {
    /// Load config from the platform config directory.
    /// If no config exists, generate the default.
    /// If the config is broken, back it up and reset.
    pub(crate) fn load() -> Result<Self> {
        use anyhow::Context;
        let path = platform::config_dir().join("config.toml");

        if !path.exists() {
            return Self::write_default(&path);
        }

        let content = std::fs::read_to_string(&path)?;
        match toml::from_str::<Self>(&content) {
            Ok(config) => {
                log::info!("Loaded config from {}", path.display());
                // Numbers Flux cannot draw with give way to the
                // defaults, and each is said: in the log, and on the
                // terminal Flux was started from.
                let defaults: Self = toml::from_str(DEFAULT_CONFIG_TOML)
                    .context("the built-in default config does not parse")?;
                let (config, refused) = config.usable_or(&defaults);
                #[expect(
                    clippy::print_stderr,
                    reason = "what the program says of the config to the terminal it was started from"
                )]
                for line in &refused {
                    log::warn!("config: {line}");
                    eprintln!("flux: config: {line}");
                }
                Ok(config)
            }
            Err(e) => {
                Self::backup_and_reset(&path, &e);
                Self::write_default(&path)
            }
        }
    }

    /// `self` with every number Flux cannot draw with replaced by the
    /// one in `fallback`, and a line for each one replaced.
    ///
    /// A config is hand-edited, and an editor that saves as you type
    /// passes through `0` on the way to `0.9`. A text size of zero, a
    /// negative line height or a width of `nan` would stop the window
    /// drawing, or stop it altogether; none of them is ever taken.
    pub(crate) fn usable_or(&self, fallback: &Self) -> (Self, Vec<String>) {
        let mut config = self.clone();
        let mut refused = Vec::new();
        config.keep_usable_measures(fallback, &mut refused);
        config.keep_usable_scrollback_and_cursor(fallback, &mut refused);
        config.keep_usable_window_size(fallback, &mut refused);
        (config, refused)
    }

    /// The sizes given as fractions (text, line height, padding, the
    /// sidebar's width): each out of its range is replaced by
    /// `fallback`'s, with a line in `refused`.
    fn keep_usable_measures(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        let mut check = |what: &str, value: &mut f32, kept: f32, (least, most): (f32, f32)| {
            // (`nan` fails both comparisons, so it is refused too.)
            if !(*value >= least && *value <= most) {
                refused.push(format!(
                    "{what} = {value} is not between {least} and {most}; keeping {kept}"
                ));
                *value = kept;
            }
        };
        check(
            "[font] size",
            &mut self.font.size,
            fallback.font.size,
            FONT_SIZE,
        );
        check(
            "[ui] font_size",
            &mut self.ui.font_size,
            fallback.ui.font_size,
            UI_FONT_SIZE_RANGE,
        );
        check(
            "[font] line_height",
            &mut self.font.line_height,
            fallback.font.line_height,
            LINE_HEIGHT,
        );
        check(
            "[window] padding_horizontal",
            &mut self.window.padding_horizontal,
            fallback.window.padding_horizontal,
            PADDING,
        );
        check(
            "[window] padding_vertical",
            &mut self.window.padding_vertical,
            fallback.window.padding_vertical,
            PADDING,
        );
        check(
            "[sidebar] width",
            &mut self.sidebar.width,
            fallback.sidebar.width,
            SIDEBAR_WIDTH,
        );
    }

    /// A scrollback longer than Flux keeps, or a cursor style it
    /// does not draw, is replaced by `fallback`'s, with a line in
    /// `refused`.
    fn keep_usable_scrollback_and_cursor(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        if self.scrollback.lines > SCROLLBACK_MOST {
            refused.push(format!(
                "[scrollback] lines = {} is more than {SCROLLBACK_MOST}; keeping {}",
                self.scrollback.lines, fallback.scrollback.lines
            ));
            self.scrollback.lines = fallback.scrollback.lines;
        }
        if !matches!(self.cursor.style.as_str(), "block" | "underline") {
            refused.push(format!(
                "[cursor] style = \"{}\" is neither \"block\" nor \"underline\"; keeping \"{}\"",
                self.cursor.style, fallback.cursor.style
            ));
            self.cursor.style.clone_from(&fallback.cursor.style);
        }
    }

    /// A window side out of its range is replaced by `fallback`'s,
    /// with a line in `refused`.
    fn keep_usable_window_size(&mut self, fallback: &Self, refused: &mut Vec<String>) {
        let (least, most) = WINDOW_SIDE;
        for (what, value, kept) in [
            (
                "[window] width",
                &mut self.window.width,
                fallback.window.width,
            ),
            (
                "[window] height",
                &mut self.window.height,
                fallback.window.height,
            ),
        ] {
            if *value < least || *value > most {
                refused.push(format!(
                    "{what} = {value} is not between {least} and {most}; keeping {kept}"
                ));
                *value = kept;
            }
        }
    }

    /// Write the default config file and return the parsed defaults.
    fn write_default(path: &Path) -> Result<Self> {
        use anyhow::Context;
        // Read before it is written: a default that does not parse
        // never becomes the user's config file.
        let config: Self = toml::from_str(DEFAULT_CONFIG_TOML)
            .context("the built-in default config does not parse; no config file was written")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, DEFAULT_CONFIG_TOML)?;
        log::info!("Generated default config at {}", path.display());

        Ok(config)
    }

    #[cfg(test)]
    pub(crate) fn from_str_for_test(toml_str: &str) -> Result<Self> {
        Ok(toml::from_str(toml_str)?)
    }

    /// Back up a broken config file and warn the user.
    #[expect(
        clippy::print_stderr,
        reason = "what the program says of a broken config to the terminal it was started from"
    )]
    fn backup_and_reset(path: &Path, error: &toml::de::Error) {
        let backup_path = path.with_extension("toml.bak");
        if let Err(e) = std::fs::copy(path, &backup_path) {
            log::error!("Failed to backup config: {e}");
        }

        eprintln!();
        eprintln!("  ⚡ Warning: Config file has errors.");
        eprintln!("     {}", path.display());
        eprintln!("     Error: {error}");
        eprintln!("     Backed up to: {}", backup_path.display());
        eprintln!("     Reset to defaults. Your old config is in the backup.");
        eprintln!();
    }
}

/// Set `[theme] name` in the config file at `path`. See [`set_values`].
pub(crate) fn set_theme_name(path: &Path, name: &str) -> Result<()> {
    set_values(path, &[("theme", "name", toml_edit::Value::from(name))])
}

/// Set each `[table] key = value` in the config file at `path`,
/// leaving every other line, comment and blank line as it was, along
/// with the file's line endings, its permissions, and its being a
/// symlink if it is one (the file the link points at is the one
/// written). All of them or none: one write.
///
/// Written beside the real file and moved into place, so a failure
/// part-way leaves the old file whole. A file the user has made
/// read-only is not written: that is an error.
pub(crate) fn set_values(path: &Path, values: &[(&str, &str, toml_edit::Value)]) -> Result<()> {
    use anyhow::Context;
    edit_toml_file(path, |document| {
        for (table_name, key, new) in values {
            if !document.contains_key(table_name) {
                // A new table goes at the very end. Comments that end
                // the file belong to the table above them (the list of
                // keys under `[keys]`): they stay above the new one,
                // or a line uncommented there later would land in it.
                let mut table = toml_edit::Table::new();
                let above = document.trailing().as_str().unwrap_or("").to_string();
                if !above.trim().is_empty() {
                    table.decor_mut().set_prefix(format!("{above}\n"));
                    document.set_trailing("");
                }
                document.insert(table_name, toml_edit::Item::Table(table));
            }
            let item = document
                .entry(table_name)
                .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
            let table = item
                .as_table_like_mut()
                .with_context(|| format!("`{table_name}` in the config is not a table"))?;
            set_in_place(table, key, new.clone())
                .with_context(|| format!("[{table_name}] in the config"))?;
        }
        Ok(())
    })
}

/// Set `key` in `table` to `value`. A value already there is changed
/// in place, so a comment after it stays on its line. A key that
/// holds a table of its own is not a value to replace: that is an
/// error, and the table is left alone.
pub(crate) fn set_in_place(
    table: &mut dyn toml_edit::TableLike,
    key: &str,
    value: toml_edit::Value,
) -> Result<()> {
    match table.get_mut(key) {
        Some(toml_edit::Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = value;
            *old.decor_mut() = decor;
        }
        Some(toml_edit::Item::None) | None => {
            table.insert(key, toml_edit::Item::Value(value));
        }
        Some(_) => anyhow::bail!("`{key}` is a table, not a value"),
    }
    Ok(())
}

/// Change the TOML file at `path` with `edit`, keeping every line,
/// comment and blank line `edit` does not touch, along with the
/// file's line endings, byte-order mark, permissions, and its being
/// a symlink if it is one (the file the link points at is the one
/// written).
///
/// Written beside the real file and moved into place, so a failure
/// part-way leaves the old file whole. A file the user has made
/// read-only is not written: that is an error.
pub(crate) fn edit_toml_file(
    path: &Path,
    edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>,
) -> Result<()> {
    use anyhow::Context;
    use std::io::Write;

    // The real file: one kept in a dotfiles folder and linked into
    // place must stay a link, with the change in the real file.
    let real =
        std::fs::canonicalize(path).with_context(|| format!("finding {}", path.display()))?;
    let about = std::fs::metadata(&real).with_context(|| format!("reading {}", real.display()))?;
    anyhow::ensure!(about.is_file(), "{} is not a plain file", real.display());
    anyhow::ensure!(
        !about.permissions().readonly(),
        "{} is read-only",
        real.display()
    );
    let text =
        std::fs::read_to_string(&real).with_context(|| format!("reading {}", real.display()))?;
    // toml_edit writes Unix line endings and no byte-order mark;
    // both are put back as they were found.
    let (bom, body) = match text.strip_prefix('\u{feff}') {
        Some(body) => ("\u{feff}", body),
        None => ("", text.as_str()),
    };
    let crlf = body.contains("\r\n");

    let mut document: toml_edit::DocumentMut = body
        .parse()
        .with_context(|| format!("{} does not parse", real.display()))?;
    edit(&mut document)?;
    let mut out = document.to_string();
    if crlf {
        out = out.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let out = format!("{bom}{out}");

    // Named for this process, so two Flux windows cannot write over
    // each other's half-made file.
    let partial = real.with_extension(format!("toml.partial-{}", std::process::id()));
    let written = (|| -> std::io::Result<()> {
        // The same permissions as the file it replaces, from before
        // a byte is in it: a private config must not sit for a
        // moment in a file anyone can read.
        let mut file = std::fs::File::create(&partial)?;
        file.set_permissions(about.permissions())?;
        file.write_all(out.as_bytes())?;
        // On disk before it takes the config's name: a power cut
        // must not leave an empty config.
        file.sync_all()?;
        std::fs::rename(&partial, &real)
    })();
    if written.is_err()
        && let Err(e) = std::fs::remove_file(&partial)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("could not remove {}: {e}", partial.display());
    }
    written.with_context(|| format!("writing {}", real.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> FluxConfig {
        toml::from_str(DEFAULT_CONFIG_TOML).unwrap()
    }

    /// A config to fall back on that differs from the shipped one in
    /// every number `usable_or` checks.
    fn unlike_shipped() -> FluxConfig {
        let mut fallback = shipped();
        fallback.font.size = 17.0;
        fallback.font.line_height = 1.5;
        fallback.window.padding_horizontal = 3.0;
        fallback.window.padding_vertical = 5.0;
        fallback.sidebar.width = 333.0;
        fallback.ui.font_size = 15.0;
        fallback.scrollback.lines = 77;
        fallback.window.width = 900;
        fallback.window.height = 700;
        fallback
    }

    /// The ends of each range are themselves usable; one step past
    /// either end is not, and the fallback's value is kept — the
    /// fallback handed in, not the shipped default.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "a number in range is kept as given and a refused one gives the fallback's own number, bit for bit"
    )]
    fn each_number_is_kept_within_its_range_and_refused_outside_it() {
        type Field = fn(&mut FluxConfig) -> &mut f32;
        let fallback = unlike_shipped();

        let floats: [(&str, Field, (f32, f32)); 6] = [
            ("[font] size", |c| &mut c.font.size, FONT_SIZE),
            (
                "[font] line_height",
                |c| &mut c.font.line_height,
                LINE_HEIGHT,
            ),
            (
                "[window] padding_horizontal",
                |c| &mut c.window.padding_horizontal,
                PADDING,
            ),
            (
                "[window] padding_vertical",
                |c| &mut c.window.padding_vertical,
                PADDING,
            ),
            ("[sidebar] width", |c| &mut c.sidebar.width, SIDEBAR_WIDTH),
            (
                "[ui] font_size",
                |c| &mut c.ui.font_size,
                UI_FONT_SIZE_RANGE,
            ),
        ];
        for (what, field, (least, most)) in floats {
            for edge in [least, most] {
                let mut config = shipped();
                *field(&mut config) = edge;
                let (mut usable, refused) = config.usable_or(&fallback);
                assert!(refused.is_empty(), "{what} = {edge}: {refused:?}");
                assert_eq!(*field(&mut usable), edge);
            }
            for bad in [least - 0.01, most + 0.01, f32::NAN, f32::INFINITY] {
                let mut config = shipped();
                *field(&mut config) = bad;
                let (mut usable, refused) = config.usable_or(&fallback);
                assert_eq!(refused.len(), 1, "{what} = {bad}");
                assert!(refused[0].starts_with(what), "{refused:?}");
                let kept = *field(&mut fallback.clone());
                assert_eq!(*field(&mut usable), kept, "{what} = {bad}");
            }
        }
    }

    /// As for the numbers with a range: the longest scrollback is
    /// usable, one line more is not, and the fallback's is kept.
    #[test]
    fn scrollback_is_kept_up_to_its_most_and_refused_past_it() {
        let fallback = unlike_shipped();
        let mut config = shipped();
        config.scrollback.lines = SCROLLBACK_MOST;
        assert!(config.usable_or(&fallback).1.is_empty());
        config.scrollback.lines = SCROLLBACK_MOST + 1;
        let (usable, refused) = config.usable_or(&fallback);
        assert!(refused[0].starts_with("[scrollback] lines"), "{refused:?}");
        assert_eq!(usable.scrollback.lines, 77);
    }

    /// As for the numbers with a range: a window side at either end
    /// is usable, one past is not, and the fallback's is kept.
    #[test]
    fn a_window_side_is_kept_within_its_range_and_refused_outside_it() {
        let fallback = unlike_shipped();
        for (width, height, bad) in [
            (WINDOW_SIDE.0, WINDOW_SIDE.1, 0),
            (0, 800, 1),
            (1200, 4_000_000_000, 1),
            (WINDOW_SIDE.0 - 1, WINDOW_SIDE.1 + 1, 2),
        ] {
            let mut config = shipped();
            config.window.width = width;
            config.window.height = height;
            let (usable, refused) = config.usable_or(&fallback);
            assert_eq!(refused.len(), bad, "{width}x{height}: {refused:?}");
            if bad == 2 {
                assert_eq!((usable.window.width, usable.window.height), (900, 700));
            }
        }
    }

    #[test]
    fn pre_theme_config_still_parses_and_resolves_defaults() {
        let config = FluxConfig::from_str_for_test(
            r##"
            [font]
            family = "Menlo"
            size = 14.0
            weight = "normal"
            style = "normal"
            line_height = 1.2
            [window]
            title = "t"
            width = 100
            height = 100
            padding_horizontal = 0
            padding_vertical = 0
            [theme]
            background = "#24283b"
            foreground = "#c0caf5"
            "##,
        )
        .expect("old-style config must parse");
        let theme = config.theme.resolve();
        // Untouched palette slots keep Tokyo Night Storm.
        assert_eq!(
            theme.ansi(1),
            flux_types::Color::from_hex("#f7768e").unwrap()
        );
        assert_eq!(theme.cursor, theme.foreground);
    }

    #[test]
    fn palette_overrides_apply_and_bad_hex_keeps_default() {
        let config = FluxConfig::from_str_for_test(
            r##"
            [font]
            family = "Menlo"
            size = 14.0
            weight = "normal"
            style = "normal"
            line_height = 1.2
            [window]
            title = "t"
            width = 100
            height = 100
            padding_horizontal = 0
            padding_vertical = 0
            [theme]
            background = "#000000"
            foreground = "#ffffff"
            red = "#ff0000"
            green = "not-a-color"
            "##,
        )
        .unwrap();
        let theme = config.theme.resolve();
        assert_eq!(
            theme.ansi(1),
            flux_types::Color::from_hex("#ff0000").unwrap()
        );
        // Invalid hex warned and kept the built-in green.
        assert_eq!(
            theme.ansi(2),
            flux_types::Color::from_hex("#73daca").unwrap()
        );
        assert_eq!(
            theme.background,
            flux_types::Color::from_hex("#000000").unwrap()
        );
    }

    #[test]
    fn theme_ui_overrides_single_slots_and_derives_the_rest() {
        let toml_str = r##"
            version = 1
            [font]
            family = "Menlo"
            size = 14.0
            weight = "regular"
            style = "regular"
            line_height = 1.2
            [window]
            title = "Flux"
            width = 800
            height = 600
            padding_horizontal = 10.0
            padding_vertical = 10.0
            [theme]
            background = "#101010"
            foreground = "#eeeeee"
            blue = "#3366ff"
            [theme.ui]
            selection = "#ff000080"
            notice_bg = "#222222"
            bogus_key = "#123456"
        "##;
        let config: FluxConfig = toml::from_str(toml_str).expect("parses");
        let theme = config.theme.resolve();
        // Derived: accent follows the overridden blue.
        assert_eq!(
            theme.ui.accent,
            flux_types::Color::from_hex("#3366ff").unwrap()
        );
        // Overridden slot, with alpha from the 8-digit hex.
        let sel = theme.ui.selection;
        assert!((sel.r - 1.0).abs() < 0.01 && sel.g < 0.01);
        assert!((sel.a - 0.5).abs() < 0.01);
        assert_eq!(
            theme.ui.notice_bg,
            flux_types::Color::from_hex("#222222").unwrap()
        );
        // Untouched slot keeps its derived/default value.
        assert_eq!(
            theme.ui.input_text,
            flux_types::Color::from_hex("#eeeeee").unwrap()
        );
    }

    fn theme_of(toml: &str) -> ThemeConfig {
        #[derive(Deserialize)]
        struct Only {
            theme: ThemeConfig,
        }
        toml::from_str::<Only>(toml).unwrap().theme
    }

    /// The config Flux writes on a first run names the default theme,
    /// and gets the look Flux has always had, with nothing to report.
    #[test]
    fn the_shipped_config_names_the_default_theme() {
        let config = FluxConfig::from_str_for_test(DEFAULT_CONFIG_TOML).unwrap();
        assert_eq!(
            config.theme.name.as_deref(),
            Some(crate::theme::DEFAULT_THEME)
        );
        assert!(!config.theme.sets_colors());
        let (theme, problems) = config.theme.resolve_with(&crate::theme::Themes::built_in());
        assert_eq!(problems, Vec::<String>::new());
        let default = flux_types::ResolvedTheme::default();
        assert_eq!(theme.background, default.background);
        assert_eq!(theme.ansi, default.ansi);
    }

    /// A config from before themes had files: no `name`, colors set
    /// key by key. It looks exactly as it did.
    #[test]
    fn colors_in_an_older_config_still_apply() {
        let old = theme_of(
            r##"
            [theme]
            background = "#101010"
            foreground = "#fafafa"
            red = "#ff0000"
            [theme.ui]
            accent = "#00ff00"
            "##,
        );
        assert!(old.sets_colors());
        let (theme, problems) = old.resolve_with(&crate::theme::Themes::built_in());
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(theme, old.resolve(), "the old rule, untouched");
        assert_eq!(
            theme.background,
            flux_types::Color::from_hex("#101010").unwrap()
        );
        assert_eq!(
            theme.ui.accent,
            flux_types::Color::from_hex("#00ff00").unwrap()
        );
    }

    /// Once a theme is named, colors come from it alone: color keys
    /// left in the config cannot bend it.
    #[test]
    fn a_named_theme_is_not_bent_by_colors_left_in_the_config() {
        let both = theme_of(
            r##"
            [theme]
            name = "catppuccin-latte"
            background = "#101010"
            red = "#ff0000"
            "##,
        );
        let (theme, problems) = both.resolve_with(&crate::theme::Themes::built_in());
        assert_eq!(problems, Vec::<String>::new());
        let latte = crate::theme::Themes::built_in()
            .load("catppuccin-latte")
            .unwrap()
            .theme;
        assert_eq!(theme, latte);
    }

    /// A theme that cannot be loaded is said, by name, with the ones
    /// there are; Flux starts in the default theme.
    #[test]
    fn a_theme_that_is_not_there_is_reported_and_the_default_used() {
        let typo = theme_of("[theme]\nname = \"tokio-night\"\n");
        let (theme, problems) = typo.resolve_with(&crate::theme::Themes::built_in());
        assert_eq!(theme, flux_types::ResolvedTheme::default());
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0]
                .starts_with("no theme called \"tokio-night\" (there are: tokyo-night-storm, "),
            "{}",
            problems[0]
        );
    }

    /// Writing the theme's name changes that one value: comments,
    /// spacing and every other key come through untouched.
    /// A table the file does not have yet is added at its end, below
    /// the comments that close the file: those belong to the table
    /// above them (the list of keys under `[keys]`), and a line
    /// uncommented there later must still be a key.
    #[test]
    fn a_new_table_goes_below_the_files_last_comments() {
        let dir = std::env::temp_dir().join(format!("flux-newtable-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            "[font]\nsize = 14.0\n\n[keys]\n# Every action:\n# new_tab = \"cmd+t\"\n",
        )
        .unwrap();
        set_values(
            &path,
            &[
                ("cursor", "style", toml_edit::Value::from("underline")),
                ("cursor", "blink", toml_edit::Value::from(true)),
            ],
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let (keys, list, cursor) = (
            text.find("[keys]").unwrap(),
            text.find("# new_tab").unwrap(),
            text.find("[cursor]").unwrap(),
        );
        assert!(keys < list && list < cursor, "{text}");
        assert!(text.contains("style = \"underline\"") && text.contains("blink = true"));
        // Uncommented, the key is still under [keys].
        let edited = text.replace("# new_tab", "new_tab");
        let parsed: toml::Table = toml::from_str(&edited).unwrap();
        assert!(parsed["keys"].as_table().unwrap().contains_key("new_tab"));
        assert_eq!(parsed["cursor"].as_table().unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn setting_the_theme_name_leaves_the_rest_of_the_file_alone() {
        let dir = std::env::temp_dir().join(format!("flux-setname-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        // The shipped config: only the one line differs afterwards.
        std::fs::write(&path, DEFAULT_CONFIG_TOML).unwrap();
        set_theme_name(&path, "catppuccin-latte").unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            after,
            DEFAULT_CONFIG_TOML.replacen(
                "name = \"tokyo-night-storm\"",
                "name = \"catppuccin-latte\"",
                1
            )
        );
        assert!(!dir.join("config.toml.partial").exists());

        // An older config: a [theme] table with colors and no name,
        // and a comment on the line.
        let old = "# mine\n[font]\nsize = 14.0 # big\n\n[theme]\n# colors\nbackground = \"#101010\"\n\n[sidebar]\nwidth = 200\n";
        std::fs::write(&path, old).unwrap();
        set_theme_name(&path, "tokyo-night").unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            after,
            "# mine\n[font]\nsize = 14.0 # big\n\n[theme]\n# colors\nbackground = \"#101010\"\nname = \"tokyo-night\"\n\n[sidebar]\nwidth = 200\n"
        );
        // Changing it again keeps a comment after the value.
        std::fs::write(&path, "[theme]\nname = \"a\" # the theme\n").unwrap();
        set_theme_name(&path, "b").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[theme]\nname = \"b\" # the theme\n"
        );

        // No [theme] at all: one is added.
        std::fs::write(&path, "[font]\nsize = 14.0\n").unwrap();
        set_theme_name(&path, "tokyo-night").unwrap();
        let parsed: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(parsed["theme"]["name"].as_str(), Some("tokyo-night"));
        assert_eq!(parsed["font"]["size"].as_float(), Some(14.0));

        // A file that does not parse is left exactly as it was.
        std::fs::write(&path, "[theme\n").unwrap();
        assert!(set_theme_name(&path, "x").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[theme\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A config that is a link into a dotfiles folder stays a link:
    /// the file it points at is the one changed. Permissions and
    /// Windows line endings come through, and a read-only file is
    /// refused, not written over.
    #[cfg(unix)]
    #[test]
    fn setting_the_theme_name_respects_links_permissions_and_line_endings() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("flux-setname-link-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let real = dir.join("dotfiles").join("flux.toml");
        let link = dir.join("config.toml");
        std::fs::write(&real, "[theme]\nname = \"a\"\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        set_theme_name(&link, "b").unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink(),
            "still a link"
        );
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            "[theme]\nname = \"b\"\n"
        );
        let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "permissions kept");
        let leftovers: Vec<_> = std::fs::read_dir(dir.join("dotfiles"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(leftovers.len(), 1, "no partial file left: {leftovers:?}");

        // Windows line endings and a byte-order mark are kept.
        std::fs::write(
            &real,
            "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[theme]\r\nname = \"a\"\r\n",
        )
        .unwrap();
        set_theme_name(&link, "b").unwrap();
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[theme]\r\nname = \"b\"\r\n"
        );

        // Read-only: refused, and left as it was.
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o444)).unwrap();
        let error = format!("{:#}", set_theme_name(&link, "c").unwrap_err());
        assert!(error.contains("is read-only"), "{error}");
        assert!(
            std::fs::read_to_string(&real)
                .unwrap()
                .contains("name = \"b\"")
        );
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
