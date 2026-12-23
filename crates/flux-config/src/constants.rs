use flux_file::Format;

use crate::setting::settings;

pub(crate) const FILE: &str = "config.toml";
// The old Flux's default settings file, as it shipped: what a person
// with no settings file is given at the first start, to change.
pub(crate) const DEFAULT_FILE: &str = include_str!("../default-config.toml");
pub(crate) const THEMES: &str = "themes";
// The settings file's format: at version 1, the old Flux's, with no
// migration yet. A file may be a megabyte: the old Flux's default
// settings file is about twelve kilobytes.
pub(crate) const FORMAT: Format = Format {
    migrations: &[],
    max_bytes: 1024 * 1024,
};

pub(crate) const WINDOW: &str = "window";
pub(crate) const TITLE: &str = "title";
pub(crate) const WIDTH: &str = "width";
pub(crate) const HEIGHT: &str = "height";
pub(crate) const SIDEBAR: &str = "sidebar";
pub(crate) const VISIBLE: &str = "visible";
pub(crate) const THEME: &str = "theme";
pub(crate) const NAME: &str = "name";
pub(crate) const KEYS: &str = "keys";

// The old Flux's range for a side of the window: past it a window
// cannot be drawn well, or at all.
const WINDOW_SIDE_LEAST: u32 = 200;
const WINDOW_SIDE_MOST: u32 = 16_000;

// The settings Flux uses, a row each: its name here, where it is in
// the file, its kind, what it may be and what it is when the file
// does not set it. The code that reads a setting takes all of that
// from its row. `USED`, every row, is public for the settings screen
// that will be drawn from it; that step adds what the screen needs
// besides. The defaults are the old Flux's, from its default settings
// file, and so is the sidebar's range: past it a window cannot be
// drawn well.
settings! {
    WINDOW_TITLE = [WINDOW] TITLE: Text { default: "Flux — 1.21 gigawatts" };
    WINDOW_WIDTH = [WINDOW] WIDTH: Whole {
        least: WINDOW_SIDE_LEAST, most: WINDOW_SIDE_MOST, default: 1200
    };
    WINDOW_HEIGHT = [WINDOW] HEIGHT: Whole {
        least: WINDOW_SIDE_LEAST, most: WINDOW_SIDE_MOST, default: 800
    };
    SIDEBAR_VISIBLE = [SIDEBAR] VISIBLE: OnOrOff { default: true };
    SIDEBAR_WIDTH = [SIDEBAR] WIDTH: Number { least: 60.0, most: 2000.0, default: 230.0 };
    THEME_NAME = [THEME] NAME: Name {};
}

// The old Flux's settings that nothing here uses yet, names only. A
// file that sets one reads with no complaint, and the log lists it.
// Each leaves this table for a row of `USED` when Flux uses it.
pub(crate) const LATER: [(&str, &[&str]); 15] = [
    (
        "font",
        &["family", "size", "weight", "style", "line_height"],
    ),
    (
        WINDOW,
        &["padding_horizontal", "padding_vertical", "confirm_quit"],
    ),
    (THEME, &["alt_screen_background", "bold_is_bright"]),
    (SIDEBAR, &["rail", "animate"]),
    ("session", &["restore"]),
    ("cursor", &["style", "blink"]),
    ("ui", &["font_size", "font_family"]),
    ("input", &["color"]),
    ("completion", &["show_hidden"]),
    ("terminal", &["osc52_write"]),
    ("shell", &["login"]),
    ("scrollback", &["lines"]),
    ("blocks", &["enabled"]),
    ("footer", &["show"]),
    ("accessibility", &["enabled"]),
];

// Colors set in `[theme]` itself, the way before themes had files. The
// old Flux used them only while `name` was unset, and asked for them
// to be moved into a theme file; they wait with `LATER`.
pub(crate) const THEME_COLORS: [&str; 21] = [
    "background",
    "foreground",
    "cursor",
    "block_header",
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
    "ui",
];
