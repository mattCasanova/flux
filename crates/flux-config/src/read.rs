use std::fmt::Display;
use std::path::Path;

use flux_file::{CreateError, FileError};
use flux_math::Size;
use flux_math::num::f32_from_f64;
use toml::{Table, Value};

use crate::config::{Config, Sidebar, Window};
use crate::constants::{
    DEFAULT_FILE, DEFAULT_HEIGHT, DEFAULT_SIDEBAR_SHOWN, DEFAULT_SIDEBAR_WIDTH, DEFAULT_TITLE,
    DEFAULT_WIDTH, FORMAT, HEIGHT, KEYS, LATER, NAME, SIDEBAR, SIDEBAR_WIDTH, THEME, THEME_COLORS,
    TITLE, USED, VISIBLE, WIDTH, WINDOW, WINDOW_SIDE,
};
use crate::error::{Problem, Wanted};

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub config: Config,
    pub problems: Vec<Problem>,
    // What the file sets that Flux does not use yet, as "[font] size".
    pub later: Vec<String>,
}

// None when there is no file. A file that cannot be read at all
// (`flux-file` says why) is an error, and every setting is then the
// default; the file is left as it is.
pub fn read(file: &Path) -> Result<Option<Loaded>, FileError> {
    Ok(flux_file::read(file, &FORMAT)?.map(|table| settings(&table)))
}

// The old Flux's: where there is no settings file, its default one is
// written, comments and all, so a person has a file to change and
// Flux one to save in. Never over a file that is there. What it
// holds is given back, as `read` would give it.
pub fn create_default(file: &Path) -> Result<Loaded, CreateError> {
    flux_file::create(file, DEFAULT_FILE, &FORMAT).map(|table| settings(&table))
}

// Read leniently and reported strictly, as a theme file is: every
// setting that can be used is, and each that cannot is named and left
// at its default, so one mistake never costs the rest of the file.
fn settings(table: &Table) -> Loaded {
    let mut problems = Vec::new();
    let mut later = Vec::new();
    check_names(table, &mut problems, &mut later);
    let theme = text_of(table, THEME, NAME, &mut problems);
    say_colors_unused(table, theme.as_deref());
    let config = Config {
        window: Window {
            title: text_of(table, WINDOW, TITLE, &mut problems)
                .unwrap_or_else(|| DEFAULT_TITLE.to_owned()),
            size: Size::new(
                f32::from(side(table, WIDTH, DEFAULT_WIDTH, &mut problems)),
                f32::from(side(table, HEIGHT, DEFAULT_HEIGHT, &mut problems)),
            ),
        },
        sidebar: Sidebar {
            shown: flag(table, SIDEBAR, VISIBLE, &mut problems).unwrap_or(DEFAULT_SIDEBAR_SHOWN),
            width: sidebar_width(table, &mut problems),
        },
        theme,
        keys: keys(table, &mut problems),
    };
    Loaded {
        config,
        problems,
        later,
    }
}

fn check_names(table: &Table, problems: &mut Vec<Problem>, later: &mut Vec<String>) {
    for (key, value) in table {
        if key == KEYS {
            continue;
        }
        if listed(&LATER, "", key) {
            later.push(key.clone());
            continue;
        }
        let Some(section) = section_named(key) else {
            problems.push(Problem::UnknownKey {
                section: None,
                key: key.clone(),
            });
            continue;
        };
        let Value::Table(settings) = value else {
            problems.push(Problem::NotATable(section));
            continue;
        };
        for name in settings.keys() {
            if listed(&USED, section, name) {
                continue;
            }
            if listed(&LATER, section, name)
                || (section == THEME && THEME_COLORS.contains(&name.as_str()))
            {
                later.push(format!("[{section}] {name}"));
                continue;
            }
            problems.push(Problem::UnknownKey {
                section: Some(section.to_owned()),
                key: name.clone(),
            });
        }
    }
}

fn section_named(key: &str) -> Option<&'static str> {
    USED.iter()
        .chain(LATER.iter())
        .map(|&(section, _)| section)
        .find(|section| !section.is_empty() && *section == key)
}

fn listed(table: &[(&str, &[&str])], section: &str, key: &str) -> bool {
    table
        .iter()
        .any(|(listed, keys)| *listed == section && keys.contains(&key))
}

fn setting<'a>(table: &'a Table, section: &str, key: &str) -> Option<&'a Value> {
    table.get(section)?.as_table()?.get(key)
}

const fn wrong(section: &'static str, key: &'static str, wanted: Wanted) -> Problem {
    Problem::WrongType {
        section,
        key,
        wanted,
    }
}

fn refused(
    section: &'static str,
    key: &'static str,
    value: impl Display,
    (least, most): (impl Display, impl Display),
    kept: impl Display,
) -> Problem {
    Problem::Refused {
        section,
        key,
        value: value.to_string(),
        least: least.to_string(),
        most: most.to_string(),
        kept: kept.to_string(),
    }
}

fn text_of(
    table: &Table,
    section: &'static str,
    key: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    let value = setting(table, section, key)?;
    let Value::String(text) = value else {
        problems.push(wrong(section, key, Wanted::Text));
        return None;
    };
    Some(text.clone())
}

fn flag(
    table: &Table,
    section: &'static str,
    key: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<bool> {
    let value = setting(table, section, key)?;
    let Value::Boolean(flag) = value else {
        problems.push(wrong(section, key, Wanted::TrueOrFalse));
        return None;
    };
    Some(*flag)
}

fn side(table: &Table, key: &'static str, default: u16, problems: &mut Vec<Problem>) -> u16 {
    let Some(value) = setting(table, WINDOW, key) else {
        return default;
    };
    let Value::Integer(whole) = value else {
        problems.push(wrong(WINDOW, key, Wanted::WholeNumber));
        return default;
    };
    let (least, most) = WINDOW_SIDE;
    match u16::try_from(*whole) {
        Ok(side) if (least..=most).contains(&side) => side,
        Ok(_) | Err(_) => {
            problems.push(refused(WINDOW, key, whole, WINDOW_SIDE, default));
            default
        }
    }
}

// Whole or not, as in the old Flux's file (`width = 230`).
fn sidebar_width(table: &Table, problems: &mut Vec<Problem>) -> f32 {
    let Some(value) = setting(table, SIDEBAR, WIDTH) else {
        return DEFAULT_SIDEBAR_WIDTH;
    };
    let (number, written) = match value {
        // One too big for an i32 is far past the most, so refused.
        Value::Integer(whole) => (
            i32::try_from(*whole).map_or(f64::INFINITY, f64::from),
            whole.to_string(),
        ),
        Value::Float(number) => (*number, number.to_string()),
        Value::String(_)
        | Value::Boolean(_)
        | Value::Datetime(_)
        | Value::Array(_)
        | Value::Table(_) => {
            problems.push(wrong(SIDEBAR, WIDTH, Wanted::Number));
            return DEFAULT_SIDEBAR_WIDTH;
        }
    };
    let (least, most) = SIDEBAR_WIDTH;
    // NaN fails both, so it is refused too.
    if number >= f64::from(least) && number <= f64::from(most) {
        return f32_from_f64(number);
    }
    problems.push(refused(
        SIDEBAR,
        WIDTH,
        written,
        SIDEBAR_WIDTH,
        DEFAULT_SIDEBAR_WIDTH,
    ));
    DEFAULT_SIDEBAR_WIDTH
}

fn keys(table: &Table, problems: &mut Vec<Problem>) -> Vec<(String, String)> {
    let Some(value) = table.get(KEYS) else {
        return Vec::new();
    };
    let Value::Table(lines) = value else {
        problems.push(Problem::NotATable(KEYS));
        return Vec::new();
    };
    let mut keys = Vec::new();
    for (action, chord) in lines {
        let Value::String(chord) = chord else {
            problems.push(Problem::ChordNotText(action.clone()));
            continue;
        };
        keys.push((action.clone(), chord.clone()));
    }
    keys
}

// Not a mistake, but a surprise if unsaid: someone may be editing
// colors that do nothing. The old Flux said the same.
fn say_colors_unused(table: &Table, theme: Option<&str>) {
    let Some(name) = theme else {
        return;
    };
    let Some(Value::Table(settings)) = table.get(THEME) else {
        return;
    };
    if THEME_COLORS.iter().any(|key| settings.contains_key(*key)) {
        log::info!(
            "[theme] names {name:?}; the color keys in config.toml are not used. \
             Move them into a theme file to keep them."
        );
    }
}
