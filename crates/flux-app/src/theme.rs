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
pub(crate) const DEFAULT_THEME: &str = "tokyo-night-storm";

/// The built-in theme whose sixteen colors a light theme borrows
/// when it does not set its own.
const LIGHT_STOCK: &str = "catppuccin-latte";

/// The largest theme file read. A real one is two or three kilobytes.
const MAX_FILE_BYTES: u64 = 256 * 1024;

/// The themes built into Flux: file name (without `.toml`) and text.
/// `resources/themes/tokyo-night-storm.toml` doubles as the commented
/// reference for writing one.
pub(crate) const BUILT_IN: [(&str, &str); 8] = [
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
        "tokyo-night-neon",
        include_str!("../../../resources/themes/tokyo-night-neon.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("../../../resources/themes/catppuccin-mocha.toml"),
    ),
    (
        "catppuccin-macchiato",
        include_str!("../../../resources/themes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin-frappe",
        include_str!("../../../resources/themes/catppuccin-frappe.toml"),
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
pub(crate) struct Loaded {
    /// The name to show for it.
    pub title: String,
    pub theme: ResolvedTheme,
    /// What in the file could not be used, one line each. Empty for a
    /// clean file.
    pub problems: Vec<String>,
}

/// The line of `text` that byte `at` is on, counted from 1. Counted
/// in bytes, so `at` may be anywhere, inside a character or past the
/// end.
pub(crate) fn line_of(text: &[u8], at: usize) -> usize {
    text.iter().take(at).filter(|byte| **byte == b'\n').count() + 1
}

/// Read a theme from the text of its file. `fallback_title` names it
/// when the file gives no `name`.
///
/// An error only when there is nothing to build on: the text is not
/// TOML, or `background` or `foreground` is missing or not a color.
/// Anything less is a line in [`Loaded::problems`].
pub(crate) fn parse(text: &str, fallback_title: &str) -> Result<Loaded> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        // Which line, so a long file can be fixed without a hunt.
        let line = e.span().map(|span| line_of(text.as_bytes(), span.start));
        // The parser's message can run over two lines; make it one.
        let why = e.message().lines().collect::<Vec<_>>().join(", ");
        match line {
            Some(line) => anyhow::anyhow!("not valid TOML (line {line}): {why}"),
            None => anyhow::anyhow!("not valid TOML: {why}"),
        }
    })?;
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
    // A color a theme leaves out is taken from a built-in theme that
    // suits the background: the sixteen cannot be worked out from
    // two, and a dark theme's would vanish on a light page. Looked
    // up only when one is left out (the stock themes set all their
    // own, so this never asks for itself).
    let set: Vec<Option<Color>> = ANSI_KEYS
        .iter()
        .map(|key| optional(&table, key, "", &mut problems))
        .collect();
    let mut ansi = if set.iter().all(Option::is_some) {
        [Color::default(); 16]
    } else {
        stock_colors(background)
    };
    for (slot, color) in ansi.iter_mut().zip(set) {
        if let Some(color) = color {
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
                    problems.push(format!("[ui] `{}` is not a color Flux has", tidy(key, 40)));
                } else if let Some(color) = optional(ui, key, "[ui] ", &mut problems) {
                    theme.ui.set_by_name(key, color);
                }
            }
            theme.ui.follow(|name| ui.contains_key(name));
        }
        Some(_) => problems.push("`ui` must be a table: write it as [ui]".into()),
    }

    let mut title = fallback_title.to_string();
    match table.get("name") {
        None => {}
        Some(toml::Value::String(name)) if !tidy(name, 40).is_empty() => title = tidy(name, 40),
        Some(_) => problems.push("`name` must be a line of text".into()),
    }

    for key in table.keys() {
        let known = matches!(
            key.as_str(),
            "name" | "background" | "foreground" | "cursor" | "block_header" | "ui"
        ) || ANSI_KEYS.contains(&key.as_str());
        if !known {
            problems.push(format!("`{}` is not a key a theme has", tidy(key, 40)));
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
    Color::from_hex(text).with_context(|| {
        format!(
            "\"{}\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
            tidy(text, 20)
        )
    })
}

/// Text from a theme file made fit to show: one line, no control or
/// direction-changing characters, at most `most` characters.
fn tidy(text: &str, most: usize) -> String {
    let clean: String = text
        .trim()
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    if clean.chars().count() <= most {
        return clean;
    }
    let mut cut: String = clean.chars().take(most.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The sixteen colors of the built-in theme that suits `background`:
/// the default dark theme's, or the light one's.
fn stock_colors(background: Color) -> [Color; 16] {
    let light = 0.2126 * background.r + 0.7152 * background.g + 0.0722 * background.b > 0.5;
    if !light {
        return ResolvedTheme::default().ansi;
    }
    light_stock_colors().unwrap_or_else(|e| {
        log::error!("{e:#}; the dark stock colors are used in its place");
        ResolvedTheme::default().ansi
    })
}

/// The sixteen colors of the light stock theme. An error is a fault
/// in the theme as built in, not in anything of the user's.
fn light_stock_colors() -> Result<[Color; 16]> {
    let (_, text) = BUILT_IN
        .iter()
        .find(|(name, _)| *name == LIGHT_STOCK)
        .with_context(|| format!("the light stock theme {LIGHT_STOCK} is not built in"))?;
    // Read straight from its sixteen keys, not through `parse`: a
    // stock theme that lost a color would otherwise ask for itself
    // without end.
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("the light stock theme {LIGHT_STOCK} does not parse"))?;
    let mut colors = [Color::default(); 16];
    for (slot, key) in colors.iter_mut().zip(ANSI_KEYS) {
        *slot = table
            .get(key)
            .and_then(|value| color_of(value).ok())
            .with_context(|| format!("the light stock theme {LIGHT_STOCK} does not set `{key}`"))?;
    }
    Ok(colors)
}

/// True for a name that may be a theme's file name: letters, digits,
/// `-` and `_`. Never a path, so it cannot lead out of the folder.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// One color a theme sets: a key at the top of its file, or one
/// under `[ui]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    /// `background`, `foreground`, `cursor` and the sixteen numbered
    /// colors.
    Base(&'static str),
    /// A color of Flux's own chrome.
    Ui(&'static str),
}

impl Slot {
    /// Every slot, in the order a theme file lists them.
    pub(crate) fn all() -> Vec<Self> {
        ["background", "foreground", "cursor"]
            .into_iter()
            .chain(ANSI_KEYS)
            .map(Slot::Base)
            .chain(UiColors::NAMES.into_iter().map(Slot::Ui))
            .collect()
    }

    /// The key as the theme file spells it.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Base(key) | Self::Ui(key) => key,
        }
    }

    /// The key as a person reads it: "Bright black", "Tab focused bg".
    pub(crate) fn label(self) -> String {
        // Two slots are called `cursor`: the terminal's, and the one
        // in Flux's own input box and fields.
        if self == Self::Ui("cursor") {
            return "Input cursor".to_string();
        }
        let words = self.key().replace('_', " ");
        let mut letters = words.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => words,
        }
    }

    /// The slot's color in `theme`. `None`, and an error in the log,
    /// for a slot whose key is no color of a theme: a bug in whatever
    /// made the slot.
    pub(crate) fn color_in(self, theme: &ResolvedTheme) -> Option<Color> {
        let color = match self {
            Self::Base("background") => Some(theme.background),
            Self::Base("foreground") => Some(theme.foreground),
            Self::Base("cursor") => Some(theme.cursor),
            Self::Base(key) => ANSI_KEYS
                .iter()
                .zip(&theme.ansi)
                .find(|(ansi, _)| **ansi == key)
                .map(|(_, color)| *color),
            Self::Ui(key) => theme.ui.get_by_name(key),
        };
        if color.is_none() {
            log::error!("{self:?} is not a color of a theme");
        }
        color
    }
}

/// The text of a theme file that sets every color of `theme`: what
/// colors set the old way in the config become when they are first
/// edited as a theme. Every chrome color is written, worked out or
/// not, so that the window looks the same the moment after as the
/// moment before.
///
/// An error, and no text, if a slot's color cannot be read: a theme
/// file is never written with a color guessed.
fn written_out(title: &str, theme: &ResolvedTheme) -> Result<String> {
    let mut text = format!("name = {}\n\n", toml_edit::Value::from(title));
    let line = |key: &str, color: Color| format!("{key} = \"{}\"\n", color.to_hex());
    let read = |slot: Slot| {
        slot.color_in(theme)
            .with_context(|| format!("the theme has no color for `{}`", slot.key()))
    };
    for slot in Slot::all() {
        if let Slot::Base(key) = slot {
            text.push_str(&line(key, read(slot)?));
        }
    }
    text.push_str(&line("block_header", theme.block_header));
    text.push_str("\n[ui]\n");
    for slot in Slot::all() {
        if let Slot::Ui(key) = slot {
            text.push_str(&line(key, read(slot)?));
        }
    }
    Ok(text)
}

/// Write `text` to `file`, which must not exist yet: a copy never
/// lands on a file of the user's, even one made a moment ago by
/// another window.
fn write_new(file: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    let written = out.write_all(text.as_bytes()).and_then(|()| out.sync_all());
    if written.is_err()
        && let Err(e) = std::fs::remove_file(file)
    {
        log::warn!("could not remove {}: {e}", file.display());
    }
    written
}

/// Where themes come from: the built-in set, and the user's folder
/// when there is one.
#[derive(Debug, Clone, Default)]
pub(crate) struct Themes {
    dir: Option<PathBuf>,
}

impl Themes {
    /// The built-in themes only.
    pub(crate) fn built_in() -> Self {
        Self::default()
    }

    /// The built-in themes, and the files in `dir`.
    pub(crate) const fn with_dir(dir: PathBuf) -> Self {
        Self { dir: Some(dir) }
    }

    /// Load the theme called `name`: a built-in one, else
    /// `<name>.toml` in the user's folder. The error says what is
    /// wrong in a few words, cause first; the file's full path goes
    /// to the log, not into the message.
    pub(crate) fn load(&self, name: &str) -> Result<Loaded> {
        // Letter case is not told apart: on a disk that does not tell
        // it apart either, `Tokyo-Night.toml` would otherwise stand
        // in for the built-in theme.
        if let Some((built_in, text)) = BUILT_IN
            .iter()
            .find(|(built_in, _)| built_in.eq_ignore_ascii_case(name))
        {
            return parse(text, built_in).with_context(|| format!("built-in theme {built_in}"));
        }
        if !plain_name(name) {
            bail!(
                "\"{}\" is not a theme name: use letters, digits, - and _",
                tidy(name, 30)
            );
        }
        // Naming what there is turns a typo into a one-line fix.
        let missing = || {
            anyhow::anyhow!(
                "no theme called \"{name}\" (there are: {})",
                self.names().join(", ")
            )
        };
        let Some(dir) = &self.dir else {
            return Err(missing());
        };
        let file = dir.join(format!("{name}.toml"));
        let unreadable = |e: std::io::Error| {
            log::warn!("could not read {}: {e}", file.display());
            anyhow::anyhow!("theme {name}: its file cannot be read ({})", e.kind())
        };
        let about = match std::fs::metadata(&file) {
            Ok(about) => about,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(missing()),
            Err(e) => return Err(unreadable(e)),
        };
        // Not a pipe or a device, and not huge: this runs before the
        // window opens, and must not wait on, or swallow, either.
        if !about.is_file() {
            bail!("theme {name}: {name}.toml is not a plain file");
        }
        if about.len() > MAX_FILE_BYTES {
            bail!(
                "theme {name}: {name}.toml is {} bytes, far too big for a theme",
                about.len()
            );
        }
        let text = std::fs::read_to_string(&file).map_err(unreadable)?;
        parse(&text, name).map_err(|e| {
            log::warn!("{} was not used: {e:#}", file.display());
            anyhow::anyhow!("theme {name}: {e:#}")
        })
    }

    /// Set one color of the theme in use and say which theme now
    /// holds it.
    ///
    /// The user's own theme is changed in its file, comments and all
    /// else kept (see `config::edit_toml_file`: a linked file stays a
    /// link, a read-only one is refused). A built-in theme is never
    /// changed: a copy of it is made in the user's folder, under a
    /// name not yet taken, and the color is set in the copy. With no
    /// theme named (`current` is `None`: colors set the old way, in
    /// the config), the colors in force are written out as a theme
    /// called `custom` first.
    pub(crate) fn set_color(
        &self,
        current: Option<&str>,
        in_force: &ResolvedTheme,
        slot: Slot,
        color: Color,
    ) -> Result<String> {
        let dir = self
            .dir
            .as_ref()
            .context("there is no themes folder to save a theme in")?;
        let set = |document: &mut toml_edit::DocumentMut| -> Result<()> {
            let hex = toml_edit::Value::from(color.to_hex());
            let table: &mut dyn toml_edit::TableLike = match slot {
                Slot::Base(_) => document.as_table_mut(),
                Slot::Ui(_) => document
                    .entry("ui")
                    .or_insert(toml_edit::Item::Table(toml_edit::Table::new()))
                    .as_table_like_mut()
                    .context("`ui` is not a table")?,
            };
            crate::config::set_in_place(table, slot.key(), hex)
        };
        let built_in = current.and_then(|name| {
            BUILT_IN
                .iter()
                .find(|(built_in, _)| built_in.eq_ignore_ascii_case(name))
        });
        // A theme of the user's own: its file, in place.
        if let (Some(name), None) = (current, built_in) {
            let file = self
                .file_of(name)
                .with_context(|| format!("\"{}\" is not a theme name", tidy(name, 30)))?;
            crate::config::edit_toml_file(&file, set).with_context(|| format!("theme {name}"))?;
            return Ok(name.to_string());
        }
        // Otherwise a new file, begun from what is in force.
        let (wanted, text) = match built_in {
            Some((base, text)) => {
                let title = parse(text, base)?.title;
                let mut document: toml_edit::DocumentMut = text
                    .parse()
                    .with_context(|| format!("built-in theme {base} does not parse"))?;
                *document.entry("name").or_insert(toml_edit::Item::None) =
                    toml_edit::value(format!("{title} (custom)"));
                (format!("{base}-custom"), document.to_string())
            }
            None => ("custom".to_string(), written_out("Custom", in_force)?),
        };
        let mut document: toml_edit::DocumentMut =
            text.parse().context("the new theme does not parse")?;
        set(&mut document)?;
        std::fs::create_dir_all(dir)
            .with_context(|| format!("making the themes folder {}", dir.display()))?;
        // A name can be taken between looking and writing (another
        // window): the write refuses a file that is there, and the
        // next free name is tried.
        for _ in 0..8 {
            let name = self.free_name(&wanted)?;
            let file = dir.join(format!("{name}.toml"));
            match write_new(&file, &document.to_string()) {
                Ok(()) => return Ok(name),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e).with_context(|| format!("writing {}", file.display())),
            }
        }
        bail!("could not find a free name for the new theme")
    }

    /// Remove a theme file Flux made a moment ago and cannot use
    /// after all. Only ever called with a name `set_color` returned
    /// for a new file.
    pub(crate) fn discard(&self, name: &str) {
        let Some(file) = self.file_of(name) else {
            log::error!("asked to discard {name:?}, which is not a theme file");
            return;
        };
        if let Err(e) = std::fs::remove_file(&file) {
            log::warn!("could not remove {}: {e}", file.display());
        }
    }

    /// `wanted`, or `wanted-2`, `wanted-3`, …: the first that is not
    /// a theme already, so a copy never lands on a file of the user's.
    fn free_name(&self, wanted: &str) -> Result<String> {
        let taken = self.names();
        (1..1000)
            .map(|n| match n {
                1 => wanted.to_string(),
                n => format!("{wanted}-{n}"),
            })
            .find(|name| !taken.iter().any(|t| t.eq_ignore_ascii_case(name)))
            .with_context(|| format!("no free theme name left after {wanted}-999"))
    }

    /// The file a theme called `name` is read from: `None` for a
    /// built-in theme, for a name that cannot be a file's, and when
    /// there is no themes folder. The file need not exist.
    pub(crate) fn file_of(&self, name: &str) -> Option<PathBuf> {
        let built_in = BUILT_IN
            .iter()
            .any(|(built_in, _)| built_in.eq_ignore_ascii_case(name));
        if built_in || !plain_name(name) {
            return None;
        }
        Some(self.dir.as_ref()?.join(format!("{name}.toml")))
    }

    /// Every theme name that can be loaded: built-in ones first, in
    /// their own order, then the user's by name. Only names `load`
    /// would take, and never a second spelling of a built-in one.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
        let Some(dir) = &self.dir else {
            return names;
        };
        let mut own = match std::fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(|entry| theme_name(&entry.ok()?.path()))
                .filter(|name| {
                    plain_name(name)
                        && !names
                            .iter()
                            .any(|built_in| built_in.eq_ignore_ascii_case(name))
                })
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
    if path.extension()? != "toml" || !path.is_file() {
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
            (
                file.ui.sidebar_blocked,
                code.ui.sidebar_blocked,
                "sidebar_blocked",
            ),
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
                file.ui.popup_selected_text,
                code.ui.popup_selected_text,
                "popup_selected_text",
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
            (file.ui.input_rule, code.ui.input_rule, "input_rule"),
            (file.ui.input_prompt, code.ui.input_prompt, "input_prompt"),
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
        assert_eq!(
            loaded.theme.ansi(1),
            default.ansi(1),
            "red: the dark stock's"
        );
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
            ("background = [", "not valid TOML (line 1)"),
            (
                "background = \"#000000\"\nforeground = \"#ffffff\"\nred = \"#ff0000\"\nred = \"#00ff00\"",
                "not valid TOML (line 4): duplicate key",
            ),
        ] {
            let error = format!("{:#}", parse(text, "x").unwrap_err());
            assert!(error.contains(why), "wanted {why:?} in {error:?}");
        }
    }

    #[test]
    fn user_themes_load_by_file_name_and_cannot_replace_a_built_in_one() {
        let dir = std::env::temp_dir().join(format!("flux-themes-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let paper = "background = \"#fafafa\"\nforeground = \"#111111\"\n";
        std::fs::write(dir.join("paper.toml"), paper).unwrap();
        std::fs::write(dir.join("tokyo-night.toml"), paper).unwrap();
        std::fs::write(dir.join("notes.txt"), "not a theme").unwrap();
        // Names `load` would refuse are not offered.
        std::fs::write(dir.join("my theme.toml"), paper).unwrap();
        std::fs::write(dir.join("dot.ted.toml"), paper).unwrap();
        std::fs::write(dir.join("Catppuccin-Mocha.toml"), paper).unwrap();
        std::fs::create_dir(dir.join("folder.toml")).unwrap();
        std::fs::write(
            dir.join("huge.toml"),
            "#".repeat(flux_types::num::usize_from_u64(MAX_FILE_BYTES) + 1),
        )
        .unwrap();
        std::fs::write(
            dir.join("broken.toml"),
            "background = \"black\"\nforeground = \"#000000\"\n",
        )
        .unwrap();
        let themes = Themes::with_dir(dir.clone());

        let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
        names.extend(["broken", "huge", "paper"].map(String::from));
        assert_eq!(themes.names(), names);
        assert_eq!(
            themes.load("Tokyo-Night").unwrap().theme.background,
            Color::from_hex("#1a1b26").unwrap(),
            "a built-in name in any letter case is the built-in theme"
        );
        assert_eq!(
            themes.load("paper").unwrap().theme.background,
            Color::from_hex("#fafafa").unwrap()
        );
        assert_eq!(
            themes.load("tokyo-night").unwrap().theme.background,
            Color::from_hex("#1a1b26").unwrap(),
            "the built-in one, not the file of the same name"
        );

        // Each message leads with the cause and fits on a line.
        for (name, message) in [
            (
                "missing",
                "no theme called \"missing\" (there are: tokyo-night-storm, tokyo-night, \
                 tokyo-night-day, tokyo-night-neon, catppuccin-mocha, catppuccin-macchiato, \
                 catppuccin-frappe, catppuccin-latte, broken, huge, paper)",
            ),
            (
                "../paper",
                "\"../paper\" is not a theme name: use letters, digits, - and _",
            ),
            ("", "\"\" is not a theme name: use letters, digits, - and _"),
            (
                "broken",
                "theme broken: `background`: \"black\" is not a color; \
                 write \"#rrggbb\" or \"#rrggbbaa\"",
            ),
            (
                "huge",
                "theme huge: huge.toml is 262145 bytes, far too big for a theme",
            ),
        ] {
            assert_eq!(format!("{:#}", themes.load(name).unwrap_err()), message);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A light theme that sets two colors gets sixteen that can be
    /// read on it, not a dark theme's.
    #[test]
    fn a_light_two_color_theme_gets_colors_that_show_on_it() {
        let light = "background = \"#ffffff\"\nforeground = \"#000000\"\n";
        let loaded = parse(light, "x").unwrap();
        assert!(loaded.problems.is_empty());
        let theme = loaded.theme;
        for index in [1, 2, 3, 4, 5, 6] {
            let contrast = flux_types::contrast(theme.ansi(index), theme.background);
            assert!(contrast >= 2.5, "color {index}: {contrast}");
        }
        let dark = "background = \"#000000\"\nforeground = \"#ffffff\"\n";
        assert_eq!(
            parse(dark, "x").unwrap().theme.ansi,
            ResolvedTheme::default().ansi
        );
    }

    /// Every built-in theme keeps its chrome text readable on the
    /// surface it sits on. Dim text and accents are held to 3:1.
    /// Body text is held to nearly what the theme's own text has on
    /// its own background (some palettes are soft by design), and
    /// never needs more than 4.5:1.
    /// A built-in theme says every color itself. Flux's rules for
    /// working a color out from the others are for themes people
    /// write, which may leave things out; a theme Flux ships leaves
    /// nothing to them (Matt, 2026-12-15). A new color slot fails
    /// this until every theme has chosen its color for it.
    #[test]
    fn built_in_themes_set_every_color() {
        for (name, text) in BUILT_IN {
            let table: toml::Table = toml::from_str(text).unwrap();
            for key in ["background", "foreground", "cursor", "block_header"]
                .into_iter()
                .chain(ANSI_KEYS)
            {
                assert!(table.contains_key(key), "{name} does not set `{key}`");
            }
            let ui = table["ui"].as_table().unwrap();
            for key in UiColors::NAMES {
                assert!(ui.contains_key(key), "{name} does not set [ui] `{key}`");
            }
        }
    }

    #[test]
    fn built_in_themes_have_readable_chrome() {
        for (name, _) in BUILT_IN {
            let theme = Themes::built_in().load(name).unwrap().theme;
            let ui = &theme.ui;
            let own = flux_types::contrast(theme.foreground, theme.background);
            let body = (own * 0.85).min(4.5);
            assert!(own >= 4.0, "{name}: its own text is only {own:.2}");
            for (text, surface, least, what) in [
                (ui.tab_text, ui.tab_bg, 3.0, "sidebar text"),
                (ui.tab_focused_text, ui.tab_focused_bg, 3.0, "focused tab"),
                (ui.input_dim, theme.background, 3.0, "dim input text"),
                (ui.input_text, theme.background, body, "input text"),
                (ui.popup_file, ui.popup_bg, body, "menu text"),
                (ui.sticky_text, ui.sticky_bg, body, "sticky header"),
                (ui.notice_text, ui.notice_bg, 4.0, "notice"),
                (
                    ui.sticky_failed_text,
                    ui.sticky_failed_bg,
                    4.0,
                    "failed sticky header",
                ),
            ] {
                let contrast = flux_types::contrast(text, surface);
                assert!(
                    contrast >= least,
                    "{name}: {what} is {contrast:.2}, under {least:.2}"
                );
            }
        }
    }

    #[test]
    fn text_from_a_theme_file_is_made_fit_to_show() {
        assert_eq!(tidy("  Paper  ", 40), "Paper");
        assert_eq!(tidy("a\x1b[31m\nb\u{202e}c", 40), "a[31mbc");
        assert_eq!(tidy(&"x".repeat(100), 10), format!("{}…", "x".repeat(9)));
        let long = format!(
            "name = \"{}\"\nbackground = \"#000000\"\nforeground = \"#ffffff\"\n",
            "n".repeat(500)
        );
        assert_eq!(parse(&long, "x").unwrap().title.chars().count(), 40);
    }

    // ---- setting a color ----

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flux-theme-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn slots_cover_the_base_colors_and_every_chrome_color() {
        let slots = Slot::all();
        assert_eq!(slots.len(), 3 + 16 + UiColors::NAMES.len());
        assert_eq!(slots[0], Slot::Base("background"));
        assert_eq!(Slot::Ui("tab_focused_bg").label(), "Tab focused bg");
        let theme = Themes::built_in().load("catppuccin-mocha").unwrap().theme;
        // Every slot can be read, and reads the theme's own color.
        for slot in slots {
            assert!(slot.color_in(&theme).is_some(), "{}", slot.key());
        }
        assert_eq!(
            Slot::Base("red").color_in(&theme).unwrap().to_hex(),
            "#f38ba8"
        );
        assert_eq!(
            Slot::Ui("cursor_text").color_in(&theme).unwrap().to_hex(),
            "#1e1e2e"
        );
    }

    /// A built-in theme is not changed: the color goes into a copy
    /// with a name of its own, which loads as the built-in theme with
    /// that one color different.
    #[test]
    fn a_color_set_on_a_built_in_theme_goes_into_a_copy() {
        let dir = scratch("copy");
        let themes = Themes::with_dir(dir.clone());
        let shipped = themes.load("catppuccin-mocha").unwrap();
        let pink = Color::from_hex("#ff00aa").unwrap();
        let name = themes
            .set_color(
                Some("catppuccin-mocha"),
                &shipped.theme,
                Slot::Base("red"),
                pink,
            )
            .unwrap();
        assert_eq!(name, "catppuccin-mocha-custom");
        let copy = themes.load(&name).unwrap();
        assert_eq!(copy.title, "Catppuccin Mocha (custom)");
        assert!(copy.problems.is_empty(), "{:?}", copy.problems);
        assert_eq!(copy.theme.ansi[1], pink);
        assert_eq!(copy.theme.background, shipped.theme.background);
        assert_eq!(copy.theme.ansi[2], shipped.theme.ansi[2]);
        // The built-in one is as it was.
        assert_eq!(themes.load("catppuccin-mocha").unwrap(), shipped);

        // A second copy of the same theme does not land on the first.
        let again = themes
            .set_color(
                Some("catppuccin-mocha"),
                &shipped.theme,
                Slot::Base("green"),
                pink,
            )
            .unwrap();
        assert_eq!(again, "catppuccin-mocha-custom-2");
        assert_eq!(
            themes.load(&name).unwrap().theme.ansi[1],
            pink,
            "the first is untouched"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The user's own theme is changed in its file: the one value,
    /// with every comment and every other line as it was. A chrome
    /// color the file did not set gets a `[ui]` table.
    #[test]
    fn a_color_set_on_the_users_theme_changes_its_file_in_place() {
        let dir = scratch("own");
        let text = "# my theme\nname = \"Mine\"\nbackground = \"#101010\" # dark\nforeground = \"#eeeeee\"\n";
        std::fs::write(dir.join("mine.toml"), text).unwrap();
        let themes = Themes::with_dir(dir.clone());
        let before = themes.load("mine").unwrap().theme;
        let blue = Color::from_hex("#0000ff").unwrap();
        let name = themes
            .set_color(Some("mine"), &before, Slot::Base("background"), blue)
            .unwrap();
        assert_eq!(name, "mine");
        assert_eq!(
            std::fs::read_to_string(dir.join("mine.toml")).unwrap(),
            text.replace("#101010", "#0000ff")
        );
        themes
            .set_color(Some("mine"), &before, Slot::Ui("accent"), blue)
            .unwrap();
        let after = std::fs::read_to_string(dir.join("mine.toml")).unwrap();
        assert!(
            after.starts_with(&text.replace("#101010", "#0000ff")),
            "{after}"
        );
        assert!(after.contains("[ui]\naccent = \"#0000ff\""), "{after}");
        assert_eq!(themes.load("mine").unwrap().theme.ui.accent, blue);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// With no theme named, the colors in force are written out as a
    /// theme called `custom`, with the one color changed and every
    /// other color — the chrome's and the block header's too — exactly
    /// as it was on screen.
    #[test]
    fn a_color_set_with_no_theme_named_writes_every_color_out() {
        let dir = scratch("legacy");
        let themes = Themes::with_dir(dir.clone());
        // As a config with its own colors resolves: chrome worked
        // out the old way, a block header and a chrome color set.
        let mut in_force = ResolvedTheme {
            block_header: Color::from_hex("#ff0000").unwrap(),
            ..ResolvedTheme::default()
        };
        in_force.ui.accent = Color::from_hex("#112233").unwrap();
        let white = Color::from_hex("#ffffff").unwrap();
        let name = themes
            .set_color(None, &in_force, Slot::Base("cursor"), white)
            .unwrap();
        assert_eq!(name, "custom");
        let written = themes.load("custom").unwrap();
        assert!(written.problems.is_empty(), "{:?}", written.problems);
        assert_eq!(written.theme.cursor, white);
        for slot in Slot::all() {
            if slot != Slot::Base("cursor") {
                assert_eq!(
                    slot.color_in(&written.theme).unwrap().to_hex(),
                    slot.color_in(&in_force).unwrap().to_hex(),
                    "{}",
                    slot.key()
                );
            }
        }
        assert_eq!(written.theme.block_header.to_hex(), "#ff0000");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The user's theme file is handled with the config's care: a
    /// linked file stays a link and the real file takes the change,
    /// a read-only file is refused, and a key that holds a table is
    /// not replaced.
    #[cfg(unix)]
    #[test]
    fn a_users_theme_file_is_changed_with_care() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("care");
        let real = scratch("care-dotfiles").join("mine.toml");
        let text = "background = \"#101010\"\r\nforeground = \"#eeeeee\"\r\n";
        std::fs::write(&real, text).unwrap();
        std::os::unix::fs::symlink(&real, dir.join("mine.toml")).unwrap();
        let themes = Themes::with_dir(dir.clone());
        let theme = themes.load("mine").unwrap().theme;
        let blue = Color::from_hex("#0000ff").unwrap();
        themes
            .set_color(Some("mine"), &theme, Slot::Base("foreground"), blue)
            .unwrap();
        assert!(
            std::fs::symlink_metadata(dir.join("mine.toml"))
                .unwrap()
                .file_type()
                .is_symlink(),
            "still a link"
        );
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            text.replace("#eeeeee", "#0000ff"),
            "the real file changed, line endings kept"
        );

        std::fs::write(
            &real,
            "background = \"#101010\"\nforeground = \"#eeeeee\"\n[red]\nx = 1\n",
        )
        .unwrap();
        let error = themes
            .set_color(Some("mine"), &theme, Slot::Base("red"), blue)
            .unwrap_err();
        assert!(format!("{error:#}").contains("is a table"), "{error:#}");

        std::fs::write(&real, text).unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o444)).unwrap();
        let error = themes
            .set_color(Some("mine"), &theme, Slot::Base("background"), blue)
            .unwrap_err();
        assert!(format!("{error:#}").contains("read-only"), "{error:#}");
        assert_eq!(std::fs::read_to_string(&real).unwrap(), text);
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(real.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_color_cannot_be_saved_without_a_themes_folder() {
        let theme = ResolvedTheme::default();
        let error = Themes::built_in()
            .set_color(Some("tokyo-night"), &theme, Slot::Base("red"), theme.cursor)
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("no themes folder"),
            "{error:#}"
        );
    }
}
