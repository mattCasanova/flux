use flux_types::Color;
use toml::{Table, Value};

use crate::constants::{
    ANSI_KEYS, BACKGROUND, BLOCK_HEADER, BUILT_IN, COLOR_CHARS, CURSOR, DEFAULT_THEME, FOREGROUND,
    KEY_CHARS, LIGHT_STOCK, NAME, TITLE_CHARS, UI,
};
use crate::error::{ColorError, Problem, ThemeError};
use crate::shade::is_light;
use crate::theme::Theme;
use crate::ui::{UiColors, follow};

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    // What a list of themes shows: the file's `name`, else its own name.
    pub title: String,
    pub theme: Theme,
    pub problems: Vec<Problem>,
}

// Read leniently, reported strictly. Only `background` and `foreground`
// must be there and be colors; the rest is worked out from them when it
// is left out, and named in `problems` when it is wrong.
pub(crate) fn parse(text: &str, fallback_title: &str) -> Result<Loaded, ThemeError> {
    let table: Table = text
        .parse()
        .map_err(|source: toml::de::Error| ThemeError::NotToml {
            line: source.span().map(|span| line_of(text, span.start)),
            source: Box::new(source),
        })?;
    let mut problems = Vec::new();
    let background = required(&table, BACKGROUND)?;
    let foreground = required(&table, FOREGROUND)?;
    let cursor = optional(&table, CURSOR, false, &mut problems).unwrap_or(foreground);
    let ansi = ansi_colors(&table, background, &mut problems)?;
    let mut theme = Theme::from_palette(ansi, foreground, background, cursor);
    if let Some(color) = optional(&table, BLOCK_HEADER, false, &mut problems) {
        theme.set_block_header(color);
    }
    set_ui_colors(&table, &mut theme.ui, &mut problems);
    let title = title(&table, fallback_title, &mut problems);
    for key in table.keys() {
        if !is_known(key) {
            problems.push(Problem::UnknownKey(tidy(key, KEY_CHARS)));
        }
    }
    Ok(Loaded {
        title,
        theme,
        problems,
    })
}

fn is_known(key: &str) -> bool {
    [NAME, BACKGROUND, FOREGROUND, CURSOR, BLOCK_HEADER, UI].contains(&key)
        || ANSI_KEYS.contains(&key)
}

fn required(table: &Table, key: &'static str) -> Result<Color, ThemeError> {
    let value = table.get(key).ok_or(ThemeError::Missing(key))?;
    color_of(value).map_err(|why| ThemeError::BadColor { key, why })
}

fn optional(table: &Table, key: &str, in_ui: bool, problems: &mut Vec<Problem>) -> Option<Color> {
    match color_of(table.get(key)?) {
        Ok(color) => Some(color),
        Err(why) => {
            problems.push(Problem::BadColor {
                key: tidy(key, KEY_CHARS),
                in_ui,
                why,
            });
            None
        }
    }
}

fn color_of(value: &Value) -> Result<Color, ColorError> {
    let Value::String(text) = value else {
        return Err(ColorError::NotText);
    };
    Color::from_hex(text).ok_or_else(|| ColorError::NotHex(tidy(text, COLOR_CHARS)))
}

// A theme that sets only some of the sixteen gets the rest from a
// stock theme: the default for a dark background, a light one for a
// light background, so they can be seen on it.
fn ansi_colors(
    table: &Table,
    background: Color,
    problems: &mut Vec<Problem>,
) -> Result<[Color; 16], ThemeError> {
    let set = ANSI_KEYS.map(|key| optional(table, key, false, problems));
    let mut ansi = if set.iter().all(Option::is_some) {
        [background; 16]
    } else {
        stock_ansi(if is_light(background) {
            LIGHT_STOCK
        } else {
            DEFAULT_THEME
        })?
    };
    for (slot, color) in ansi.iter_mut().zip(set) {
        if let Some(color) = color {
            *slot = color;
        }
    }
    Ok(ansi)
}

// Read straight from its sixteen keys, not through `parse`: a stock
// theme that lost a color would otherwise ask for itself without end.
fn stock_ansi(name: &'static str) -> Result<[Color; 16], ThemeError> {
    let first = ANSI_KEYS[0];
    let stock: Option<Table> = BUILT_IN
        .iter()
        .find(|(built_in, _)| *built_in == name)
        .and_then(|(_, text)| text.parse().ok());
    let stock = stock.ok_or(ThemeError::Stock { name, key: first })?;
    let mut colors = [Color::BLACK; 16];
    for (slot, key) in colors.iter_mut().zip(ANSI_KEYS) {
        *slot = stock
            .get(key)
            .and_then(|value| color_of(value).ok())
            .ok_or(ThemeError::Stock { name, key })?;
    }
    Ok(colors)
}

fn set_ui_colors(table: &Table, colors: &mut UiColors, problems: &mut Vec<Problem>) {
    match table.get(UI) {
        None => {}
        Some(Value::Table(ui)) => {
            for key in ui.keys() {
                if colors.get(key).is_none() {
                    problems.push(Problem::UnknownUiKey(tidy(key, KEY_CHARS)));
                    continue;
                }
                if let Some(color) = optional(ui, key, true, problems) {
                    colors.set(key, color);
                }
            }
            follow(colors, |name| ui.contains_key(name));
        }
        Some(_) => problems.push(Problem::UiNotATable),
    }
}

fn title(table: &Table, fallback: &str, problems: &mut Vec<Problem>) -> String {
    match table.get(NAME) {
        Some(Value::String(name)) if !tidy(name, TITLE_CHARS).is_empty() => tidy(name, TITLE_CHARS),
        None => fallback.to_owned(),
        Some(_) => {
            problems.push(Problem::NameNotText);
            fallback.to_owned()
        }
    }
}

pub(crate) fn line_of(text: &str, at: usize) -> usize {
    text.bytes().take(at).filter(|byte| *byte == b'\n').count() + 1
}

// Text from a file, fit to show: no control characters, none of the
// characters that turn the direction text runs in, no blanks at the
// ends, and cut with an ellipsis past `most` characters.
pub(crate) fn tidy(text: &str, most: usize) -> String {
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

#[cfg(test)]
mod tests {
    use std::error::Error;

    use flux_types::Color;

    use super::{Loaded, parse, tidy};
    use crate::constants::{BLUE, GREEN, RED};
    use crate::shade::contrast;
    use crate::themes::Themes;

    fn loaded(text: &str) -> Loaded {
        parse(text, "mine").unwrap_or_else(|error| panic!("{error}"))
    }

    fn hex(text: &str) -> Color {
        Color::from_hex(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn two_colors_make_a_theme() {
        let loaded = loaded("background = \"#ffffff\"\nforeground = \"#000000\"\n");
        assert_eq!(loaded.title, "mine");
        assert_eq!(loaded.problems, []);
        let theme = loaded.theme;
        assert_eq!(theme.background, Color::WHITE);
        assert_eq!(
            theme.cursor, theme.foreground,
            "the cursor follows the text"
        );
        // Worked out for a light background, not borrowed from a dark
        // theme.
        assert!(theme.ui.tab_bg.r > 0.8, "{:?}", theme.ui.tab_bg);
        assert!(theme.ui.popup_bg.r > 0.8);
    }

    #[test]
    fn a_theme_with_mistakes_still_loads_and_names_each_one() {
        let loaded = loaded(
            r##"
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
        "##,
        );
        assert_eq!(loaded.title, "Half Right");
        assert_eq!(loaded.theme.ansi[GREEN], hex("#00ff00"));
        assert_eq!(loaded.theme.ui.accent, hex("#ff00ff"));
        let stock = Themes::built_in()
            .load("tokyo-night-storm")
            .unwrap_or_else(|error| panic!("{error}"))
            .theme;
        assert_eq!(
            loaded.theme.ansi[RED], stock.ansi[RED],
            "red: the dark stock's"
        );
        assert_eq!(loaded.theme.ansi[BLUE], stock.ansi[BLUE]);
        let mut said: Vec<String> = loaded.problems.iter().map(ToString::to_string).collect();
        said.sort();
        assert_eq!(
            said,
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
        ] {
            let error = parse(text, "x").map(|_| ()).unwrap_err().to_string();
            assert!(error.contains(why), "wanted {why:?} in {error:?}");
        }
    }

    #[test]
    fn toml_that_does_not_parse_says_where_and_keeps_the_reason() {
        let text = "background = \"#000000\"\nforeground = \"#ffffff\"\nred = \"#ff0000\"\nred = \"#00ff00\"";
        let error = parse(text, "x").map(|_| ()).unwrap_err();
        assert_eq!(error.to_string(), "not valid TOML (line 4)");
        let cause = error.source().map_or_else(String::new, ToString::to_string);
        assert!(cause.contains("duplicate key"), "{cause}");
    }

    #[test]
    fn a_light_two_color_theme_gets_colors_that_show_on_it() {
        let theme = loaded("background = \"#ffffff\"\nforeground = \"#000000\"\n").theme;
        for index in 1..=6 {
            let seen = contrast(theme.ansi[index], theme.background);
            assert!(seen >= 2.5, "color {index}: {seen}");
        }
        let dark = loaded("background = \"#000000\"\nforeground = \"#ffffff\"\n").theme;
        let stock = Themes::built_in()
            .load("tokyo-night-storm")
            .unwrap_or_else(|error| panic!("{error}"))
            .theme;
        assert_eq!(dark.ansi, stock.ansi);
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
        assert_eq!(loaded(&long).title.chars().count(), 40);
    }
}
