use flux_math::num::f32_from_u32;
use flux_math::{Padding, Point, Size};
use toml::{Table, Value};

use crate::constants::{
    COMPLETION_SHOW_HIDDEN, CURSOR_BLINK, CURSOR_STYLE, FONT_FAMILY, FONT_LINE_HEIGHT, FONT_SIZE,
    FONT_STYLE, FONT_WEIGHT, FOOTER_MUTED, FOOTER_SHOW, INPUT_COLOR, KEYS, SCROLLBACK_LINES,
    SESSION_RESTORE, SHELL_LOGIN, SIDEBAR_ANIMATE, SIDEBAR_RAIL, SIDEBAR_VISIBLE, SIDEBAR_WIDTH,
    TERMINAL_OPTION_AS_ALT, TERMINAL_OSC52_WRITE, THEME_BOLD_IS_BRIGHT, THEME_NAME, UI_ALL_FONTS,
    UI_FONT_FAMILY, UI_FONT_SIZE, UI_FONT_WEIGHT, WINDOW_HEIGHT, WINDOW_PADDING_HORIZONTAL,
    WINDOW_PADDING_VERTICAL, WINDOW_TITLE, WINDOW_WIDTH, WINDOW_X, WINDOW_Y,
};
use crate::error::Problem;
use crate::value;

// What the settings file says, each value already checked: one that
// could not be used is the default here, and named in `Loaded`.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub font: Font,
    pub window: Window,
    pub sidebar: Sidebar,
    pub theme: Theme,
    pub cursor: Cursor,
    pub terminal: Terminal,
    pub scrollback: Scrollback,
    pub footer: Footer,
    pub ui: Ui,
    pub input: Input,
    pub completion: Completion,
    pub session: Session,
    pub shell: Shell,
    // `[keys]`: action names and chords as written, for the keymap to
    // read and say what it cannot use.
    pub keys: Vec<(String, String)>,
}

// `[font]`: the terminal's text. A family that is not installed is
// for whoever loads fonts to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub weight: FontWeight,
    pub style: FontStyle,
    // A line's height, as a multiple of `size`.
    pub line_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStyle {
    Normal,
    Italic,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub title: String,
    pub size: Size,
    // Where its corner was at the last quit, from the main screen's
    // corner. None where the file does not say: the system places it.
    pub place: Option<Point>,
    // The room kept clear between the panes and what is round them.
    pub padding: Padding,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sidebar {
    pub shown: bool,
    // As wide as its icons, where it is shown at all.
    pub rail: bool,
    // A rail slides open and closed; off, it jumps.
    pub animate: bool,
    // The full panel's, whichever of the two it starts as.
    pub width: f32,
}

// `[theme]`: which theme, and what goes with whichever theme is in
// use. The colors themselves are the theme's file's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    // A built-in theme, or a file in the themes folder. None means
    // the default theme.
    pub name: Option<String>,
    // Bold text in the bright one of its color (bold blue is drawn
    // in bright blue), as iTerm and Terminal.app draw it.
    pub bold_is_bright: bool,
}

// `[cursor]`: the cursor of a pane's program, where the program
// asks for no shape of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub style: CursorStyle,
    // On and off about once a second, where typing goes.
    pub blink: bool,
}

// The old Flux's two: a block over the whole cell, or a line under
// the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorStyle {
    Block,
    Underline,
}

// `[terminal]`: what a program in a pane is sent and may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub option_as_alt: OptionAsAlt,
    // A program in a pane may put text on the system's clipboard (OSC
    // 52). None may read it, whatever this says.
    pub osc52_write: bool,
}

// Which of a Mac's Option keys are sent to a program as Alt, and
// type no characters of their own. Off a Mac it says nothing: Alt
// is Alt there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionAsAlt {
    Neither,
    Left,
    Right,
    Both,
}

// `[scrollback]`: what is kept of what has left a pane's screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrollback {
    // How many lines a pane keeps: past that the oldest go. None
    // keeps nothing.
    pub lines: u32,
}

// `[footer]`: the strip at the window's foot, which says the folder of
// the pane in focus and its branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footer {
    pub show: bool,
    // Its buttons in gray, with only what was added and removed in color.
    pub muted: bool,
}

// `[ui]`: the text of Flux's own screens, apart from the terminal's.
#[derive(Clone, Debug, PartialEq)]
pub struct Ui {
    // The size of their main text, in points.
    pub font_size: f32,
    // Empty for the system's own.
    pub font_family: String,
    // How heavy their plain words are. One that stands out among them is
    // a step heavier.
    pub font_weight: UiWeight,
    // The settings page offers every font installed for the terminal, and
    // not only those the system marks as monospace: some that are, are
    // not marked.
    pub all_fonts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiWeight {
    Normal,
    Semibold,
    Bold,
}

// `[input]`: the line a command is typed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    // The line is colored as it is typed: a command the shell can run in
    // one color, and one it cannot in another.
    pub color: bool,
}

// `[completion]`: what Tab offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    // Names that start with a dot are offered with the rest, after them.
    // Off, they are offered once the dot is typed.
    pub show_hidden: bool,
}

// `[session]`: what Flux opens with. Read at the start alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    // The tabs, splits and folders Flux closed with are there again at
    // its next start, each shell new. Off, no file lists them.
    pub restore: bool,
}

// `[shell]`: how a pane's shell is started. Read at the start alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shell {
    pub login: Login,
}

// Whether a pane's shell is a login shell, which reads its login files
// (`.zprofile`), where a Mac's search path is set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    // As the system's own terminals do: a login shell on a Mac, and not
    // elsewhere, where the session read the login files already.
    Auto,
    Always,
    Never,
}

impl Login {
    // As the file's row reads it: no word for it but "auto".
    const fn of(read: Option<bool>) -> Self {
        match read {
            None => Self::Auto,
            Some(true) => Self::Always,
            Some(false) => Self::Never,
        }
    }

    #[must_use]
    pub const fn on(self, a_mac: bool) -> bool {
        match self {
            Self::Auto => a_mac,
            Self::Always => true,
            Self::Never => false,
        }
    }
}

impl Ui {
    // How much larger than the size they are laid out at Flux's own
    // screens are drawn: everything on them grows with their text, as in
    // the old Flux.
    #[must_use]
    pub fn zoom(&self) -> f32 {
        self.font_size / UI_FONT_SIZE.kind.default
    }
}

// Both or neither: half a place is none, and so is one with a value
// that cannot be used. Each is read whatever the other is, so a value
// that cannot be used is named in `problems` as any setting's is.
fn place(table: &Table, problems: &mut Vec<Problem>) -> Option<Point> {
    let before = problems.len();
    let place = Point::new(
        value::read(table, &WINDOW_X, problems),
        value::read(table, &WINDOW_Y, problems),
    );
    let is_whole = value::is_set(table, &WINDOW_X) && value::is_set(table, &WINDOW_Y);
    (is_whole && problems.len() == before).then_some(place)
}

fn font(table: &Table, problems: &mut Vec<Problem>) -> Font {
    Font {
        family: value::read(table, &FONT_FAMILY, problems),
        size: value::read(table, &FONT_SIZE, problems),
        weight: value::read(table, &FONT_WEIGHT, problems),
        style: value::read(table, &FONT_STYLE, problems),
        line_height: value::read(table, &FONT_LINE_HEIGHT, problems),
    }
}

fn footer(table: &Table, problems: &mut Vec<Problem>) -> Footer {
    Footer {
        show: value::read(table, &FOOTER_SHOW, problems),
        muted: value::read(table, &FOOTER_MUTED, problems),
    }
}

impl Config {
    // The one place a `Config` is made, and the one list of what is
    // in it: each setting from its row, which says what it is when
    // `table` does not set it or sets what cannot be used.
    pub(crate) fn from_table(table: &Table, problems: &mut Vec<Problem>) -> Self {
        Self {
            font: font(table, problems),
            window: Window {
                title: value::read(table, &WINDOW_TITLE, problems),
                size: Size::new(
                    f32_from_u32(value::read(table, &WINDOW_WIDTH, problems)),
                    f32_from_u32(value::read(table, &WINDOW_HEIGHT, problems)),
                ),
                place: place(table, problems),
                padding: Padding::new(
                    value::read(table, &WINDOW_PADDING_HORIZONTAL, problems),
                    value::read(table, &WINDOW_PADDING_VERTICAL, problems),
                ),
            },
            sidebar: Sidebar {
                shown: value::read(table, &SIDEBAR_VISIBLE, problems),
                rail: value::read(table, &SIDEBAR_RAIL, problems),
                animate: value::read(table, &SIDEBAR_ANIMATE, problems),
                width: value::read(table, &SIDEBAR_WIDTH, problems),
            },
            theme: Theme {
                name: value::read(table, &THEME_NAME, problems),
                bold_is_bright: value::read(table, &THEME_BOLD_IS_BRIGHT, problems),
            },
            cursor: Cursor {
                style: value::read(table, &CURSOR_STYLE, problems),
                blink: value::read(table, &CURSOR_BLINK, problems),
            },
            terminal: Terminal {
                option_as_alt: value::read(table, &TERMINAL_OPTION_AS_ALT, problems),
                osc52_write: value::read(table, &TERMINAL_OSC52_WRITE, problems),
            },
            scrollback: Scrollback {
                lines: value::read(table, &SCROLLBACK_LINES, problems),
            },
            footer: footer(table, problems),
            ui: Ui {
                font_size: value::read(table, &UI_FONT_SIZE, problems),
                font_family: value::read(table, &UI_FONT_FAMILY, problems),
                font_weight: value::read(table, &UI_FONT_WEIGHT, problems),
                all_fonts: value::read(table, &UI_ALL_FONTS, problems),
            },
            input: Input {
                color: value::read(table, &INPUT_COLOR, problems),
            },
            completion: Completion {
                show_hidden: value::read(table, &COMPLETION_SHOW_HIDDEN, problems),
            },
            session: Session {
                restore: value::read(table, &SESSION_RESTORE, problems),
            },
            shell: Shell {
                login: Login::of(value::read(table, &SHELL_LOGIN, problems)),
            },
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
