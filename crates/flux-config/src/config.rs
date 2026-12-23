use flux_math::Size;
use flux_math::num::f32_from_u32;
use toml::{Table, Value};

use crate::constants::{
    KEYS, SIDEBAR_VISIBLE, SIDEBAR_WIDTH, THEME_NAME, WINDOW_HEIGHT, WINDOW_TITLE, WINDOW_WIDTH,
};
use crate::error::Problem;
use crate::value;

// What the settings file says, each value already checked: one that
// could not be used is the default here, and named in `Loaded`.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub window: Window,
    pub sidebar: Sidebar,
    // `[theme] name`: a built-in theme, or a file in the themes folder.
    // None means the default theme.
    pub theme: Option<String>,
    // `[keys]`: action names and chords as written, for the keymap to
    // read and say what it cannot use.
    pub keys: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub title: String,
    pub size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sidebar {
    pub shown: bool,
    pub width: f32,
}

impl Config {
    // The one place a `Config` is made, and the one list of what is
    // in it: each setting from its row, which says what it is when
    // `table` does not set it or sets what cannot be used.
    pub(crate) fn from_table(table: &Table, problems: &mut Vec<Problem>) -> Self {
        let theme = value::read(table, &THEME_NAME, problems);
        Self {
            window: Window {
                title: value::read(table, &WINDOW_TITLE, problems),
                size: Size::new(
                    f32_from_u32(value::read(table, &WINDOW_WIDTH, problems)),
                    f32_from_u32(value::read(table, &WINDOW_HEIGHT, problems)),
                ),
            },
            sidebar: Sidebar {
                shown: value::read(table, &SIDEBAR_VISIBLE, problems),
                width: value::read(table, &SIDEBAR_WIDTH, problems),
            },
            theme,
            keys: keys(table, problems),
        }
    }
}

// What a table that sets nothing reads as, so the defaults are the
// rows' own. Nothing is asked of an empty table, so no problem comes
// of it.
impl Default for Config {
    fn default() -> Self {
        Self::from_table(&Table::new(), &mut Vec::new())
    }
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
