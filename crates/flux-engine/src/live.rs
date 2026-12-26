use flux_config::{Config, Footer, Sidebar};
use flux_math::Padding;
use flux_theme::Theme;
use flux_views::TerminalStyle;

use crate::terminal_font;

// What of the settings a window takes while it runs: the old Flux's list,
// but for the font's family and the line's height, which the renderer is
// told once. The rest of the file waits for the next start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    pub sidebar: Sidebar,
    pub padding: Padding,
    pub terminal: TerminalStyle,
    pub scrollback_lines: usize,
    pub footer: Footer,
}

impl Live {
    #[must_use]
    pub const fn of(config: &Config) -> Self {
        Self {
            sidebar: config.sidebar,
            padding: config.window.padding,
            terminal: terminal_font::style(config),
            scrollback_lines: terminal_font::scrollback_lines(config),
            footer: config.footer,
        }
    }
}

// What a look at the settings file found, once it had changed.
#[derive(Debug)]
pub enum SettingsRead {
    Taken {
        live: Live,
        // Boxed: a theme is many colors.
        theme: Box<Theme>,
        // What the file says that Flux could not use, each in a few
        // words: the setting has Flux's own value.
        problems: Vec<String>,
    },
    // The file cannot be read as settings at all: nothing changes.
    Refused(String),
}
