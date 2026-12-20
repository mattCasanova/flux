use flux_file::Format;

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

// The settings Flux uses, by section.
pub(crate) const USED: [(&str, &[&str]); 3] = [
    (WINDOW, &[TITLE, WIDTH, HEIGHT]),
    (SIDEBAR, &[VISIBLE, WIDTH]),
    (THEME, &[NAME]),
];

// The old Flux's settings that nothing here uses yet. A file that sets
// one reads with no complaint, and the log lists it. Each leaves this
// table for `USED` when Flux uses it.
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

// The old Flux's defaults, from its default settings file.
pub(crate) const DEFAULT_TITLE: &str = "Flux — 1.21 gigawatts";
pub(crate) const DEFAULT_WIDTH: u16 = 1200;
pub(crate) const DEFAULT_HEIGHT: u16 = 800;
pub(crate) const DEFAULT_SIDEBAR_SHOWN: bool = true;
pub(crate) const DEFAULT_SIDEBAR_WIDTH: f32 = 230.0;

// The old Flux's ranges: past them a window cannot be drawn well, or
// at all, and the default is kept.
pub(crate) const WINDOW_SIDE: (u16, u16) = (200, 16_000);
pub(crate) const SIDEBAR_WIDTH: (f32, f32) = (60.0, 2000.0);
