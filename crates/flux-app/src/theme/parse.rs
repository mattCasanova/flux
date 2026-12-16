//! Reading a theme file: every key that can be used, and a line for
//! each one that cannot.

use anyhow::{Context, Result, bail};
use flux_types::{Color, ResolvedTheme, UiColors};

use super::{ANSI_KEYS, BUILT_IN, LIGHT_STOCK};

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

/// The text of a theme file as a TOML table, or why it is not one:
/// which line, so a long file can be fixed without a hunt.
fn toml_table(text: &str) -> Result<toml::Table> {
    text.parse().map_err(|e: toml::de::Error| {
        let line = e.span().map(|span| line_of(text.as_bytes(), span.start));
        // The parser's message can run over two lines; make it one.
        let why = e.message().lines().collect::<Vec<_>>().join(", ");
        match line {
            Some(line) => anyhow::anyhow!("not valid TOML (line {line}): {why}"),
            None => anyhow::anyhow!("not valid TOML: {why}"),
        }
    })
}

/// The sixteen terminal colors of a theme. A color the theme leaves
/// out is taken from a built-in theme that suits `background`: the
/// sixteen cannot be worked out from two, and a dark theme's would
/// vanish on a light page. Looked up only when one is left out (the
/// stock themes set all their own, so this never asks for itself).
fn ansi_colors(table: &toml::Table, background: Color, problems: &mut Vec<String>) -> [Color; 16] {
    let set: Vec<Option<Color>> = ANSI_KEYS
        .iter()
        .map(|key| optional(table, key, "", problems))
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
    ansi
}

/// Take the colors a theme's `[ui]` table sets into `colors`.
fn set_ui_colors(table: &toml::Table, colors: &mut UiColors, problems: &mut Vec<String>) {
    match table.get("ui") {
        None => {}
        Some(toml::Value::Table(ui)) => {
            for key in ui.keys() {
                if !UiColors::NAMES.contains(&key.as_str()) {
                    problems.push(format!("[ui] `{}` is not a color Flux has", tidy(key, 40)));
                } else if let Some(color) = optional(ui, key, "[ui] ", problems) {
                    colors.set_by_name(key, color);
                }
            }
            colors.follow(|name| ui.contains_key(name));
        }
        Some(_) => problems.push("`ui` must be a table: write it as [ui]".into()),
    }
}

/// Read a theme from the text of its file. `fallback_title` names it
/// when the file gives no `name`.
///
/// An error only when there is nothing to build on: the text is not
/// TOML, or `background` or `foreground` is missing or not a color.
/// Anything less is a line in [`Loaded::problems`].
pub(crate) fn parse(text: &str, fallback_title: &str) -> Result<Loaded> {
    let table = toml_table(text)?;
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
    let ansi = ansi_colors(&table, background, &mut problems);
    let mut theme = ResolvedTheme::from_base(ansi, foreground, background, cursor);
    if let Some(color) = optional(&table, "block_header", "", &mut problems) {
        theme.block_header = color;
        theme.block_failed = ResolvedTheme::derive_block_failed(color, theme.ansi(1));
    }
    set_ui_colors(&table, &mut theme.ui, &mut problems);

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
pub(super) fn tidy(text: &str, most: usize) -> String {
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

/// Whether a theme on `background` is a light one: the background
/// looks more than half as light as white. It decides which stock
/// colors a theme that leaves its sixteen out is given.
pub(super) fn is_light(background: Color) -> bool {
    0.2126 * background.r + 0.7152 * background.g + 0.0722 * background.b > 0.5
}

/// The sixteen colors of the built-in theme that suits `background`:
/// the default dark theme's, or the light one's.
fn stock_colors(background: Color) -> [Color; 16] {
    if !is_light(background) {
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
