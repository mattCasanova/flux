use flux_math::Size;

use crate::constants::{
    DEFAULT_HEIGHT, DEFAULT_SIDEBAR_SHOWN, DEFAULT_SIDEBAR_WIDTH, DEFAULT_TITLE, DEFAULT_WIDTH,
};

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

impl Default for Config {
    fn default() -> Self {
        Self {
            window: Window {
                title: DEFAULT_TITLE.to_owned(),
                size: Size::new(f32::from(DEFAULT_WIDTH), f32::from(DEFAULT_HEIGHT)),
            },
            sidebar: Sidebar {
                shown: DEFAULT_SIDEBAR_SHOWN,
                width: DEFAULT_SIDEBAR_WIDTH,
            },
            theme: None,
            keys: Vec::new(),
        }
    }
}
