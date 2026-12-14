//! Themes: colors, and nothing but colors, each in a file of its own.
//!
//! `[theme] name = "…"` in the config picks one. A theme comes from
//! the set built into Flux, or from `<name>.toml` in the user's
//! themes folder. Built-in names win: a user file cannot replace one,
//! so "Tokyo Night" always means the same thing. To change a built-in
//! theme, copy it under a new name.
//!
//! A theme file is read leniently and reported strictly: every key
//! that can be used is used, and every key that cannot (a color that
//! does not parse, a key Flux does not know) is named, so that a
//! theme written by hand or by a program can be fixed line by line
//! with the window open.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use flux_types::{Color, ResolvedTheme, UiColors};

/// The theme used when the config names none.
pub const DEFAULT_THEME: &str = "tokyo-night-storm";

/// The themes built into Flux: file name (without `.toml`) and text.
/// `resources/themes/tokyo-night-storm.toml` doubles as the commented
/// reference for writing one.
pub const BUILT_IN: [(&str, &str); 5] = [
    (
        "tokyo-night-storm",
        include_str!("../../../resources/themes/tokyo-night-storm.toml"),
    ),
    (
        "tokyo-night",
        include_str!("../../../resources/themes/tokyo-night.toml"),
    ),
    (
        "tokyo-night-day",
        include_str!("../../../resources/themes/tokyo-night-day.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("../../../resources/themes/catppuccin-mocha.toml"),
    ),
    (
        "catppuccin-latte",
        include_str!("../../../resources/themes/catppuccin-latte.toml"),
    ),
];

/// The sixteen numbered colors, in order, as a theme file names them.
const ANSI_KEYS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

/// A theme read from a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The name to show for it.
    pub title: String,
    pub theme: ResolvedTheme,
    /// What in the file could not be used, one line each. Empty for a
    /// clean file.
    pub problems: Vec<String>,
}

/// Read a theme from the text of its file. `fallback_title` names it
/// when the file gives no `name`.
///
/// An error only when there is nothing to build on: the text is not
/// TOML, or `background` or `foreground` is missing or not a color.
/// Anything less is a line in [`Loaded::problems`].
pub fn parse(text: &str, fallback_title: &str) -> Result<Loaded> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| anyhow::anyhow!("not valid TOML: {}", e.message()))?;
    let mut problems = Vec::new();

    let required = |key: &str| -> Result<Color> {
        match table.get(key) {
            None => bail!("`{key}` is missing; a theme must set it"),
            Some(value) => color_of(value).with_context(|| format!("`{key}`")),
        }
    };
    let background = required("background")?;
    let foreground = required("foreground")?;

    let cursor = optional(&table, "cursor", "", &mut problems).unwrap_or(foreground);
    // A color a theme leaves out is taken from the default theme:
    // the sixteen cannot be worked out from two.
    let mut ansi = ResolvedTheme::default().ansi;
    for (slot, key) in ansi.iter_mut().zip(ANSI_KEYS) {
        if let Some(color) = optional(&table, key, "", &mut problems) {
            *slot = color;
        }
    }
    let mut theme = ResolvedTheme::from_base(ansi, foreground, background, cursor);
    if let Some(color) = optional(&table, "block_header", "", &mut problems) {
        theme.block_header = color;
        theme.block_failed = ResolvedTheme::derive_block_failed(color, theme.ansi(1));
    }

    match table.get("ui") {
        None => {}
        Some(toml::Value::Table(ui)) => {
            for key in ui.keys() {
                if !UiColors::NAMES.contains(&key.as_str()) {
                    problems.push(format!("[ui] `{key}` is not a color Flux has"));
                } else if let Some(color) = optional(ui, key, "[ui] ", &mut problems) {
                    theme.ui.set_by_name(key, color);
                }
            }
        }
        Some(_) => problems.push("`ui` must be a table: write it as [ui]".into()),
    }

    let mut title = fallback_title.to_string();
    match table.get("name") {
        None => {}
        Some(toml::Value::String(name)) if !name.trim().is_empty() => title = name.trim().into(),
        Some(_) => problems.push("`name` must be a line of text".into()),
    }

    for key in table.keys() {
        let known = matches!(
            key.as_str(),
            "name" | "background" | "foreground" | "cursor" | "block_header" | "ui"
        ) || ANSI_KEYS.contains(&key.as_str());
        if !known {
            problems.push(format!("`{key}` is not a key a theme has"));
        }
    }

    Ok(Loaded {
        title,
        theme,
        problems,
    })
}

/// An optional color in `table`: absent is fine; one that cannot be
/// used is added to `problems`, with `section` before its key.
fn optional(
    table: &toml::Table,
    key: &str,
    section: &str,
    problems: &mut Vec<String>,
) -> Option<Color> {
    match color_of(table.get(key)?) {
        Ok(color) => Some(color),
        Err(e) => {
            problems.push(format!("{section}`{key}`: {e}"));
            None
        }
    }
}

fn color_of(value: &toml::Value) -> Result<Color> {
    let toml::Value::String(text) = value else {
        bail!("must be a color in quotes, like \"#1a2b3c\"");
    };
    Color::from_hex(text)
        .with_context(|| format!("{text:?} is not a color; write \"#rrggbb\" or \"#rrggbbaa\""))
}

/// Where themes come from: the built-in set, and the user's folder
/// when there is one.
#[derive(Debug, Clone, Default)]
pub struct Themes {
    dir: Option<PathBuf>,
}

impl Themes {
    /// The built-in themes only.
    pub fn built_in() -> Self {
        Self::default()
    }

    /// The built-in themes, and the files in `dir`.
    pub fn with_dir(dir: PathBuf) -> Self {
        Self { dir: Some(dir) }
    }

    /// Load the theme called `name`: a built-in one, else
    /// `<name>.toml` in the user's folder.
    pub fn load(&self, name: &str) -> Result<Loaded> {
        if let Some((_, text)) = BUILT_IN.iter().find(|(built_in, _)| *built_in == name) {
            return parse(text, name).with_context(|| format!("built-in theme {name:?}"));
        }
        // A name is a file name, never a path out of the folder.
        let plain = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !plain {
            bail!("{name:?} is not a theme name: use letters, digits, - and _");
        }
        // Naming what there is turns a typo into a one-line fix.
        let missing = || {
            anyhow::anyhow!(
                "there is no theme called {name:?}; there are: {}",
                self.names().join(", ")
            )
        };
        let Some(dir) = &self.dir else {
            return Err(missing());
        };
        let file = dir.join(format!("{name}.toml"));
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(missing()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
        };
        parse(&text, name).with_context(|| format!("in {}", file.display()))
    }

    /// Every theme name that can be loaded: built-in ones first, in
    /// their own order, then the user's by name. A user file that
    /// shares a built-in name is left out, since the built-in one wins.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
        let Some(dir) = &self.dir else {
            return names;
        };
        let mut own = match std::fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(|entry| theme_name(&entry.ok()?.path()))
                .filter(|name| !names.contains(name))
                .collect::<Vec<_>>(),
            Err(e) => {
                log::warn!("could not list themes in {}: {e}", dir.display());
                Vec::new()
            }
        };
        own.sort();
        names.extend(own);
        names
    }
}

/// The theme name a file stands for, if it is a theme file.
fn theme_name(path: &Path) -> Option<String> {
    if path.extension()? != "toml" {
        return None;
    }
    Some(path.file_stem()?.to_str()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two colors, a channel at a time, as the eye sees them: within
    /// one step of 255.
    fn same(a: Color, b: Color) -> bool {
        let near = |x: f32, y: f32| (x - y).abs() <= 1.0 / 255.0 + f32::EPSILON;
        near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b) && near(a.a, b.a)
    }

    #[test]
    fn every_built_in_theme_is_clean() {
        let themes = Themes::built_in();
        for (name, _) in BUILT_IN {
            let loaded = themes.load(name).unwrap();
            assert_eq!(loaded.problems, Vec::<String>::new(), "{name}");
            assert_ne!(loaded.title, name, "{name} has a display name");
        }
        assert_eq!(themes.names().len(), BUILT_IN.len());
        assert!(themes.names().contains(&DEFAULT_THEME.to_string()));
    }

    /// The default theme as a file is the look Flux has always had:
    /// every color, chrome included, is the one the code held.
    #[test]
    fn the_default_theme_file_is_the_look_flux_always_had() {
        let file = Themes::built_in().load(DEFAULT_THEME).unwrap().theme;
        let code = ResolvedTheme::default();
        assert!(same(file.background, code.background));
        assert!(same(file.foreground, code.foreground));
        assert!(same(file.cursor, code.cursor));
        assert!(same(file.block_header, code.block_header));
        assert!(same(file.block_failed, code.block_failed));
        for index in 0..16 {
            assert!(same(file.ansi(index), code.ansi(index)), "color {index}");
        }
        let pairs = [
            (file.ui.accent, code.ui.accent, "accent"),
            (file.ui.divider, code.ui.divider, "divider"),
            (file.ui.cursor, code.ui.cursor, "cursor"),
            (file.ui.cursor_text, code.ui.cursor_text, "cursor_text"),
            (file.ui.selection, code.ui.selection, "selection"),
            (
                file.ui.block_selected,
                code.ui.block_selected,
                "block_selected",
            ),
            (file.ui.search_match, code.ui.search_match, "search_match"),
            (file.ui.search_focus, code.ui.search_focus, "search_focus"),
            (
                file.ui.scrollbar_thumb,
                code.ui.scrollbar_thumb,
                "scrollbar_thumb",
            ),
            (
                file.ui.scrollbar_track,
                code.ui.scrollbar_track,
                "scrollbar_track",
            ),
            (file.ui.tab_bg, code.ui.tab_bg, "tab_bg"),
            (file.ui.tab_text, code.ui.tab_text, "tab_text"),
            (
                file.ui.tab_focused_bg,
                code.ui.tab_focused_bg,
                "tab_focused_bg",
            ),
            (
                file.ui.tab_focused_text,
                code.ui.tab_focused_text,
                "tab_focused_text",
            ),
            (
                file.ui.sidebar_running,
                code.ui.sidebar_running,
                "sidebar_running",
            ),
            (
                file.ui.sidebar_finished,
                code.ui.sidebar_finished,
                "sidebar_finished",
            ),
            (
                file.ui.sidebar_failed,
                code.ui.sidebar_failed,
                "sidebar_failed",
            ),
            (file.ui.sidebar_bell, code.ui.sidebar_bell, "sidebar_bell"),
            (file.ui.titlebar_bg, code.ui.titlebar_bg, "titlebar_bg"),
            (file.ui.input_text, code.ui.input_text, "input_text"),
            (file.ui.input_dim, code.ui.input_dim, "input_dim"),
            (file.ui.popup_bg, code.ui.popup_bg, "popup_bg"),
            (
                file.ui.popup_selected_bg,
                code.ui.popup_selected_bg,
                "popup_selected_bg",
            ),
            (
                file.ui.popup_directory,
                code.ui.popup_directory,
                "popup_directory",
            ),
            (file.ui.popup_file, code.ui.popup_file, "popup_file"),
            (
                file.ui.popup_symlink,
                code.ui.popup_symlink,
                "popup_symlink",
            ),
            (file.ui.notice_bg, code.ui.notice_bg, "notice_bg"),
            (file.ui.notice_text, code.ui.notice_text, "notice_text"),
            (file.ui.sticky_bg, code.ui.sticky_bg, "sticky_bg"),
            (
                file.ui.sticky_failed_bg,
                code.ui.sticky_failed_bg,
                "sticky_failed_bg",
            ),
            (file.ui.sticky_text, code.ui.sticky_text, "sticky_text"),
            (
                file.ui.sticky_failed_text,
                code.ui.sticky_failed_text,
                "sticky_failed_text",
            ),
            (file.ui.pane_accent, code.ui.pane_accent, "pane_accent"),
        ];
        assert_eq!(pairs.len(), UiColors::NAMES.len());
        for (file, code, name) in pairs {
            assert!(same(file, code), "{name}: file {file:?}, code {code:?}");
        }
    }

    /// The reference theme sets every chrome slot, so that it shows a
    /// writer all of them.
    #[test]
    fn the_reference_theme_names_every_slot() {
        let (_, text) = BUILT_IN[0];
        let table: toml::Table = text.parse().unwrap();
        let ui = table["ui"].as_table().unwrap();
        for name in UiColors::NAMES {
            assert!(ui.contains_key(name), "[ui] {name} is not in the reference");
        }
        for key in ANSI_KEYS {
            assert!(table.contains_key(key), "{key} is not in the reference");
        }
    }

    #[test]
    fn two_colors_make_a_theme() {
        let loaded = parse(
            "background = \"#ffffff\"\nforeground = \"#000000\"\n",
            "mine",
        )
        .unwrap();
        assert_eq!(loaded.title, "mine");
        assert!(loaded.problems.is_empty());
        let theme = loaded.theme;
        assert_eq!(theme.background, Color::from_hex("#ffffff").unwrap());
        assert_eq!(
            theme.cursor, theme.foreground,
            "the cursor follows the text"
        );
        // Chrome is worked out for a light background, not borrowed
        // from a dark theme.
        assert!(theme.ui.tab_bg.r > 0.8, "{:?}", theme.ui.tab_bg);
        assert!(theme.ui.popup_bg.r > 0.8);
    }

    /// What can be used is used; what cannot is named, line by line.
    #[test]
    fn a_theme_with_mistakes_still_loads_and_names_each_one() {
        let text = r##"
            name = "Half Right"
            background = "#101010"
            foreground = "#eeeeee"
            red = "tomato"
            blue = 7
            green = "#00ff00"
            colour = "#123456"
            [ui]
            accent = "#ff00ff"
            acent = "#ff00ff"
            divider = "#12"
        "##;
        let loaded = parse(text, "half").unwrap();
        assert_eq!(loaded.title, "Half Right");
        assert_eq!(loaded.theme.ansi(2), Color::from_hex("#00ff00").unwrap());
        assert_eq!(loaded.theme.ui.accent, Color::from_hex("#ff00ff").unwrap());
        let default = ResolvedTheme::default();
        assert_eq!(loaded.theme.ansi(1), default.ansi(1), "red: the default's");
        let mut problems = loaded.problems;
        problems.sort();
        assert_eq!(
            problems,
            [
                "[ui] `acent` is not a color Flux has",
                "[ui] `divider`: \"#12\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
                "`blue`: must be a color in quotes, like \"#1a2b3c\"",
                "`colour` is not a key a theme has",
                "`red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
            ]
        );
    }

    #[test]
    fn a_theme_with_nothing_to_build_on_is_an_error() {
        for (text, why) in [
            ("foreground = \"#000000\"", "`background` is missing"),
            ("background = \"#000000\"", "`foreground` is missing"),
            (
                "background = \"black\"\nforeground = \"#000000\"",
                "`background`: \"black\" is not a color",
            ),
            ("background = [", "not valid TOML"),
        ] {
            let error = format!("{:#}", parse(text, "x").unwrap_err());
            assert!(error.contains(why), "wanted {why:?} in {error:?}");
        }
    }

    #[test]
    fn user_themes_load_by_file_name_and_cannot_replace_a_built_in_one() {
        let dir = std::env::temp_dir().join(format!("flux-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paper = "background = \"#fafafa\"\nforeground = \"#111111\"\n";
        std::fs::write(dir.join("paper.toml"), paper).unwrap();
        std::fs::write(dir.join("tokyo-night.toml"), paper).unwrap();
        std::fs::write(dir.join("notes.txt"), "not a theme").unwrap();
        let themes = Themes::with_dir(dir.clone());

        let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
        names.push("paper".into());
        assert_eq!(themes.names(), names);
        assert_eq!(
            themes.load("paper").unwrap().theme.background,
            Color::from_hex("#fafafa").unwrap()
        );
        assert_eq!(
            themes.load("tokyo-night").unwrap().theme.background,
            Color::from_hex("#1a1b26").unwrap(),
            "the built-in one, not the file of the same name"
        );

        for (name, why) in [
            (
                "missing",
                "there is no theme called \"missing\"; there are: tokyo-night-storm, \
                 tokyo-night, tokyo-night-day, catppuccin-mocha, catppuccin-latte, paper",
            ),
            ("../paper", "is not a theme name"),
            ("", "is not a theme name"),
        ] {
            let error = format!("{:#}", themes.load(name).unwrap_err());
            assert!(error.contains(why), "wanted {why:?} in {error:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
