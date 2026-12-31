use flux_file::Format;

use crate::config::{CursorStyle, FontStyle, FontWeight, OptionAsAlt, UiWeight};
use crate::setting::settings;

pub(crate) const FILE: &str = "config.toml";
// The old Flux's default settings file, as it shipped, and a line
// for each setting it had not (`[terminal] option_as_alt`): what a
// person with no settings file is given at the first start, to
// change.
pub(crate) const DEFAULT_FILE: &str = include_str!("../default-config.toml");
pub(crate) const THEMES: &str = "themes";
// The settings file's format: at version 1, the old Flux's, with no
// migration yet. A file may be a megabyte: the old Flux's default
// settings file is about twelve kilobytes.
pub(crate) const FORMAT: Format = Format {
    migrations: &[],
    max_bytes: 1024 * 1024,
};

pub(crate) const FONT: &str = "font";
pub(crate) const FAMILY: &str = "family";
pub(crate) const SIZE: &str = "size";
pub(crate) const WEIGHT: &str = "weight";
pub(crate) const STYLE: &str = "style";
pub(crate) const LINE_HEIGHT: &str = "line_height";
pub(crate) const WINDOW: &str = "window";
pub(crate) const TITLE: &str = "title";
pub(crate) const WIDTH: &str = "width";
pub(crate) const HEIGHT: &str = "height";
pub(crate) const X: &str = "x";
pub(crate) const Y: &str = "y";
pub(crate) const PADDING_HORIZONTAL: &str = "padding_horizontal";
pub(crate) const PADDING_VERTICAL: &str = "padding_vertical";
pub(crate) const SIDEBAR: &str = "sidebar";
pub(crate) const VISIBLE: &str = "visible";
pub(crate) const RAIL: &str = "rail";
pub(crate) const ANIMATE: &str = "animate";
pub(crate) const THEME: &str = "theme";
pub(crate) const NAME: &str = "name";
pub(crate) const BOLD_IS_BRIGHT: &str = "bold_is_bright";
pub(crate) const CURSOR: &str = "cursor";
pub(crate) const BLINK: &str = "blink";
pub(crate) const TERMINAL: &str = "terminal";
pub(crate) const OPTION_AS_ALT: &str = "option_as_alt";
pub(crate) const OSC52_WRITE: &str = "osc52_write";
pub(crate) const SCROLLBACK: &str = "scrollback";
pub(crate) const LINES: &str = "lines";
pub(crate) const FOOTER: &str = "footer";
pub(crate) const SHOW: &str = "show";
pub(crate) const MUTED: &str = "muted";
pub(crate) const KEYS: &str = "keys";
pub(crate) const UI: &str = "ui";
pub(crate) const UI_SIZE: &str = "font_size";
pub(crate) const UI_FAMILY: &str = "font_family";
pub(crate) const UI_WEIGHT: &str = "font_weight";
pub(crate) const UI_ALL: &str = "all_fonts";
pub(crate) const INPUT: &str = "input";
pub(crate) const COLOR: &str = "color";
pub(crate) const COMPLETION: &str = "completion";
pub(crate) const SHOW_HIDDEN: &str = "show_hidden";
pub(crate) const SESSION: &str = "session";
pub(crate) const RESTORE: &str = "restore";
pub(crate) const SHELL: &str = "shell";
pub(crate) const LOGIN: &str = "login";
// The word for "as the system's own terminals do".
pub(crate) const AUTO: &str = "auto";

// The old Flux's range for a side of the window: past it a window
// cannot be drawn well, or at all.
const WINDOW_SIDE_LEAST: u32 = 200;
const WINDOW_SIDE_MOST: u32 = 16_000;
// How far the window's corner may be from the main screen's, either
// way: below zero is a screen to its left or above it. No desk of
// screens is this wide.
const WINDOW_PLACE_MOST: f32 = 100_000.0;
// The old Flux's range for the room kept clear round the panes
// (`PADDING`), and its default file's 10 points.
const PADDING_LEAST: f32 = 0.0;
const PADDING_MOST: f32 = 400.0;
const PADDING_DEFAULT: f32 = 10.0;

// The old Flux's most for the lines kept of what has left a pane's
// screen (`SCROLLBACK_MOST`), and its default. None is a choice:
// nothing is kept.
const SCROLLBACK_LINES_MOST: u32 = 10_000_000;
const SCROLLBACK_LINES_DEFAULT: u32 = 10_000;

// The settings Flux uses, a row each: its name here, where it is in
// the file, its kind, what it may be and what it is when the file
// does not set it. The code that reads a setting takes all of that
// from its row. `USED`, every row, is public for the settings screen
// that will be drawn from it; that step adds what the screen needs
// besides. The defaults are the old Flux's, from its default settings
// file, and so is the sidebar's range: past it a window cannot be
// drawn well. The terminal's text may be from 4 to 200 points, its
// lines from half to four times that apart: the old Flux's ranges
// (`FONT_SIZE`, `LINE_HEIGHT`), outside which it would not draw. The
// text of Flux's own screens may be from 9 to 24 points, the old Flux's
// range again (`UI_FONT_SIZE_RANGE`); its family is the system's own
// where none is named. How heavy that text is has no setting in the old
// Flux (Matt, 2026-12-27).
settings! {
    FONT_FAMILY = [FONT] FAMILY: Text { default: "Menlo" };
    FONT_SIZE = [FONT] SIZE: Number { least: 4.0, most: 200.0, default: 14.0 };
    FONT_WEIGHT = [FONT] WEIGHT: Choice<FontWeight> {
        default: ("normal", FontWeight::Normal), others: &[("bold", FontWeight::Bold)]
    };
    FONT_STYLE = [FONT] STYLE: Choice<FontStyle> {
        default: ("normal", FontStyle::Normal), others: &[("italic", FontStyle::Italic)]
    };
    FONT_LINE_HEIGHT = [FONT] LINE_HEIGHT: Number { least: 0.5, most: 4.0, default: 1.2 };
    WINDOW_TITLE = [WINDOW] TITLE: Text { default: "Flux — 1.21 gigawatts" };
    WINDOW_WIDTH = [WINDOW] WIDTH: Whole {
        least: WINDOW_SIDE_LEAST, most: WINDOW_SIDE_MOST, default: 1200
    };
    WINDOW_HEIGHT = [WINDOW] HEIGHT: Whole {
        least: WINDOW_SIDE_LEAST, most: WINDOW_SIDE_MOST, default: 800
    };
    // Where the window was at the last quit, which Flux writes itself
    // (Matt, 2026-12-31). The window is placed by them only where the
    // file sets both: the 0 here is no place of its own.
    WINDOW_X = [WINDOW] X: Number {
        least: -WINDOW_PLACE_MOST, most: WINDOW_PLACE_MOST, default: 0.0
    };
    WINDOW_Y = [WINDOW] Y: Number {
        least: -WINDOW_PLACE_MOST, most: WINDOW_PLACE_MOST, default: 0.0
    };
    WINDOW_PADDING_HORIZONTAL = [WINDOW] PADDING_HORIZONTAL: Number {
        least: PADDING_LEAST, most: PADDING_MOST, default: PADDING_DEFAULT
    };
    WINDOW_PADDING_VERTICAL = [WINDOW] PADDING_VERTICAL: Number {
        least: PADDING_LEAST, most: PADDING_MOST, default: PADDING_DEFAULT
    };
    SIDEBAR_VISIBLE = [SIDEBAR] VISIBLE: OnOrOff { default: true };
    SIDEBAR_RAIL = [SIDEBAR] RAIL: OnOrOff { default: false };
    SIDEBAR_ANIMATE = [SIDEBAR] ANIMATE: OnOrOff { default: true };
    SIDEBAR_WIDTH = [SIDEBAR] WIDTH: Number { least: 60.0, most: 2000.0, default: 230.0 };
    THEME_NAME = [THEME] NAME: Name {};
    THEME_BOLD_IS_BRIGHT = [THEME] BOLD_IS_BRIGHT: OnOrOff { default: true };
    CURSOR_STYLE = [CURSOR] STYLE: Choice<CursorStyle> {
        default: ("block", CursorStyle::Block), others: &[("underline", CursorStyle::Underline)]
    };
    CURSOR_BLINK = [CURSOR] BLINK: OnOrOff { default: false };
    TERMINAL_OSC52_WRITE = [TERMINAL] OSC52_WRITE: OnOrOff { default: true };
    TERMINAL_OPTION_AS_ALT = [TERMINAL] OPTION_AS_ALT: Choice<OptionAsAlt> {
        default: ("none", OptionAsAlt::Neither),
        others: &[
            ("left", OptionAsAlt::Left),
            ("right", OptionAsAlt::Right),
            ("both", OptionAsAlt::Both),
        ]
    };
    SCROLLBACK_LINES = [SCROLLBACK] LINES: Whole {
        least: 0, most: SCROLLBACK_LINES_MOST, default: SCROLLBACK_LINES_DEFAULT
    };
    FOOTER_SHOW = [FOOTER] SHOW: OnOrOff { default: true };
    FOOTER_MUTED = [FOOTER] MUTED: OnOrOff { default: false };
    UI_FONT_SIZE = [UI] UI_SIZE: Number { least: 9.0, most: 24.0, default: 13.0 };
    UI_FONT_FAMILY = [UI] UI_FAMILY: Text { default: "" };
    UI_FONT_WEIGHT = [UI] UI_WEIGHT: Choice<UiWeight> {
        default: ("normal", UiWeight::Normal),
        others: &[("semibold", UiWeight::Semibold), ("bold", UiWeight::Bold)]
    };
    UI_ALL_FONTS = [UI] UI_ALL: OnOrOff { default: false };
    INPUT_COLOR = [INPUT] COLOR: OnOrOff { default: true };
    COMPLETION_SHOW_HIDDEN = [COMPLETION] SHOW_HIDDEN: OnOrOff { default: true };
    // On by default with a switch (Matt, 2026-12-13).
    SESSION_RESTORE = [SESSION] RESTORE: OnOrOff { default: true };
    SHELL_LOGIN = [SHELL] LOGIN: OnOffOrAuto {};
}

// The old Flux's settings that nothing here uses yet, names only. A
// file that sets one reads with no complaint, and the log lists it.
// Each leaves this table for a row of `USED` when Flux uses it.
pub(crate) const LATER: [(&str, &[&str]); 4] = [
    (WINDOW, &["confirm_quit"]),
    (THEME, &["alt_screen_background"]),
    ("blocks", &["enabled"]),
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
