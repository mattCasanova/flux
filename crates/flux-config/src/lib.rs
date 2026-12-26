mod config;
mod constants;
mod error;
mod folder;
mod read;
mod setting;
mod value;
mod write;

pub use config::{
    Config, Cursor, CursorStyle, Font, FontStyle, FontWeight, Footer, OptionAsAlt, Scrollback,
    Sidebar, Terminal, Theme, Window,
};
pub use constants::USED;
pub use error::{Problem, Wanted};
pub use flux_file::{Change, CreateError, FileError, NewValue, WriteError, Written};
pub use folder::{file_in, themes_in};
pub use read::{Loaded, create_default, read};
pub use setting::{Kind, Name, Number, OnOrOff, Setting, Text, Whole, Words};
pub use write::{SettingsFile, sidebar_width};
