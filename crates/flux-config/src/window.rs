//! `[window]`: title, size, padding, and when quitting asks first.

use serde::Deserialize;

/// `[window]`: title, size and padding.
#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct WindowConfig {
    /// The title in the title bar.
    pub title: String,
    /// Starting width, in points.
    pub width: u32,
    /// Starting height, in points.
    pub height: u32,
    /// Space left and right of the text, in points.
    pub padding_horizontal: f32,
    /// Space above and below the text, in points.
    pub padding_vertical: f32,
    /// When quitting asks first: `"running"` (while a command is
    /// running in any pane), `"always"` or `"never"`.
    #[serde(default = "default_confirm_quit")]
    pub confirm_quit: String,
}

fn default_confirm_quit() -> String {
    "running".into()
}

/// When quitting asks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmQuit {
    /// While a command is running in any pane.
    Running,
    /// Every time the window closes.
    Always,
    /// The window closes at once, with no question.
    Never,
}

impl ConfirmQuit {
    /// Every answer, in the order the settings page steps through.
    pub const ALL: [Self; 3] = [Self::Running, Self::Always, Self::Never];

    /// The word for it in the config file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Always => "always",
            Self::Never => "never",
        }
    }

    /// The choice `name` names, if it is one of the three words.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl WindowConfig {
    /// When quitting asks first.
    ///
    /// A word that is none of the three is refused before it gets
    /// here (see `FluxConfig::usable_or`); one that got here all the
    /// same was not checked, which is a bug: it is logged, and
    /// quitting asks while a command is running.
    #[must_use]
    pub fn confirm_quit(&self) -> ConfirmQuit {
        ConfirmQuit::from_name(&self.confirm_quit).unwrap_or_else(|| {
            log::error!(
                "[window] confirm_quit is {:?}, none of \"running\", \"always\", \"never\", and was not refused when the config was read; quitting asks while a command is running",
                self.confirm_quit
            );
            ConfirmQuit::Running
        })
    }
}
