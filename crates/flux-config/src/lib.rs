mod config;
mod constants;
mod error;
mod folder;
mod read;
mod setting;
mod value;
mod write;

pub use config::{
    Completion, Config, Cursor, CursorStyle, Font, FontStyle, FontWeight, Footer, Input, Login,
    OptionAsAlt, Scrollback, Session, Shell, Sidebar, Terminal, Theme, Ui, UiWeight, Window,
};
pub use constants::USED;
pub use error::{Problem, Wanted};
pub use flux_file::{Change, CreateError, FileError, NewValue, WriteError, Written};
pub use folder::{file_in, themes_in};
pub use read::{Loaded, create_default, read};
pub use setting::{Choice, Kind, Name, Number, OnOffOrAuto, OnOrOff, Setting, Text, Whole, Words};
pub use write::SettingsFile;

// Each setting's own row, for whoever shows one or changes it: where it
// is in the file, what it may be, and (`set_to`) its line with a new
// value in it.
pub mod rows {
    pub use crate::constants::{
        COMPLETION_SHOW_HIDDEN, CURSOR_BLINK, CURSOR_STYLE, FONT_FAMILY, FONT_LINE_HEIGHT,
        FONT_SIZE, FONT_STYLE, FONT_WEIGHT, FOOTER_MUTED, FOOTER_SHOW, INPUT_COLOR,
        SCROLLBACK_LINES, SESSION_RESTORE, SHELL_LOGIN, SIDEBAR_ANIMATE, SIDEBAR_RAIL,
        SIDEBAR_VISIBLE, SIDEBAR_WIDTH, TERMINAL_OPTION_AS_ALT, TERMINAL_OSC52_WRITE,
        THEME_BOLD_IS_BRIGHT, THEME_NAME, UI_ALL_FONTS, UI_FONT_FAMILY, UI_FONT_SIZE,
        UI_FONT_WEIGHT, WINDOW_HEIGHT, WINDOW_PADDING_HORIZONTAL, WINDOW_PADDING_VERTICAL,
        WINDOW_TITLE, WINDOW_WIDTH, WINDOW_X, WINDOW_Y,
    };
}
