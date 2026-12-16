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

mod edit;
mod shell;
mod theme;
mod usable;

pub(crate) use edit::{edit_toml_file, set_in_place, set_theme_name, set_values};
pub(crate) use shell::ShellConfig;
pub(crate) use theme::ThemeConfig;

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
/// taken, at launch, when the file is saved, or typed on the
/// settings page (which reads these same constants). Wider than
/// what the page's + and − step through, which keep to sensible
/// values.
pub(crate) const FONT_SIZE: (f32, f32) = (4.0, 200.0);
pub(crate) const LINE_HEIGHT: (f32, f32) = (0.5, 4.0);
/// The UI is laid out to be read at about 13 points; far from that
/// its rows no longer fit the title bar or the sidebar.
pub(crate) const UI_FONT_SIZE_RANGE: (f32, f32) = (9.0, 24.0);
pub(crate) const PADDING: (f32, f32) = (0.0, 400.0);
pub(crate) const SIDEBAR_WIDTH: (f32, f32) = (60.0, 2000.0);
pub(crate) const SCROLLBACK_MOST: usize = 10_000_000;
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
    /// `[completion]` — what Tab offers in the input box.
    #[serde(default)]
    pub completion: CompletionConfig,
    /// `[cursor]` — the text cursor's shape, and whether it blinks.
    #[serde(default)]
    pub cursor: CursorConfig,
    /// `[ui]` — the font of Flux's own screens (sidebar, settings,
    /// panels), apart from the terminal's.
    #[serde(default)]
    pub ui: UiConfig,
    /// `[terminal]` — what a program in a pane may ask of Flux.
    #[serde(default)]
    pub terminal: TerminalConfig,
    /// `[shell]` — how a pane's shell is started.
    #[serde(default)]
    pub shell: ShellConfig,
    /// `[accessibility]` — what accessibility clients may read.
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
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
    /// is refused before it gets here (see `FluxConfig::usable_or`);
    /// one that got here all the same was not checked, which is a
    /// bug: it is logged, and a block is drawn.
    pub(crate) fn look(&self) -> flux_renderer::CursorStyle {
        match self.style.as_str() {
            "block" => flux_renderer::CursorStyle::Block,
            "underline" => flux_renderer::CursorStyle::Underline,
            other => {
                log::error!(
                    "the cursor style is {other:?}, neither \"block\" nor \"underline\", and was not refused when the config was read; a block is drawn"
                );
                flux_renderer::CursorStyle::Block
            }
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
pub(crate) struct CompletionConfig {
    /// Offer names that start with a dot when no dot is typed. With
    /// a dot typed they are always offered.
    #[serde(default = "default_true")]
    pub show_hidden: bool,
}

impl Default for CompletionConfig {
    fn default() -> Self {
        Self { show_hidden: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct TerminalConfig {
    /// A program in a pane may put text on the system clipboard
    /// (OSC 52). No program may read the clipboard, whatever this
    /// says.
    #[serde(default = "default_true")]
    pub osc52_write: bool,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self { osc52_write: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct AccessibilityConfig {
    /// Offer the window to accessibility clients (macOS): the text
    /// typed into, which a dictation app reads. Read at launch.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self { enabled: true }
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
    /// When quitting asks first: `"running"` (while a command is
    /// running in any pane), `"always"` or `"never"`.
    #[serde(default = "default_confirm_quit")]
    pub confirm_quit: String,
}

fn default_confirm_quit() -> String {
    "running".into()
}

/// When quitting asks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfirmQuit {
    /// While a command is running in any pane.
    Running,
    Always,
    Never,
}

impl ConfirmQuit {
    /// Every answer, in the order the settings page steps through.
    pub(crate) const ALL: [Self; 3] = [Self::Running, Self::Always, Self::Never];

    /// The word for it in the config file.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Always => "always",
            Self::Never => "never",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl WindowConfig {
    /// When quitting asks first. A word that is none of the three is
    /// refused before it gets here (see `FluxConfig::usable_or`); one
    /// that got here all the same was not checked, which is a bug: it
    /// is logged, and quitting asks while a command is running.
    pub(crate) fn confirm_quit(&self) -> ConfirmQuit {
        ConfirmQuit::from_name(&self.confirm_quit).unwrap_or_else(|| {
            log::error!(
                "[window] confirm_quit is {:?}, none of \"running\", \"always\", \"never\", and was not refused when the config was read; quitting asks while a command is running",
                self.confirm_quit
            );
            ConfirmQuit::Running
        })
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

#[cfg(test)]
mod tests;
