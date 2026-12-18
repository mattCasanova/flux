//! `[shell]`: how a pane's shell is started.

use flux_shell::Login;
use serde::Deserialize;

/// `[shell]`: how a pane's shell is started.
#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct ShellConfig {
    /// Start the shell as a login shell.
    ///
    /// `"auto"` (on macOS, where Terminal.app and iTerm2 do; not on
    /// Linux), `true` or `false`. Kept as written, so that a word
    /// that is none of these is refused by name (see
    /// `FluxConfig::usable_or`) and does not stop the whole file
    /// being read.
    #[serde(default = "auto")]
    pub login: toml::Value,
}

fn auto() -> toml::Value {
    toml::Value::String("auto".into())
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self { login: auto() }
    }
}

impl ShellConfig {
    /// What `login` says, if it is one of the three things it may
    /// say.
    pub(crate) fn login_as_written(&self) -> Option<Login> {
        match &self.login {
            toml::Value::String(word) => (word == "auto").then_some(Login::Auto),
            toml::Value::Boolean(true) => Some(Login::Always),
            toml::Value::Boolean(false) => Some(Login::Never),
            toml::Value::Integer(_)
            | toml::Value::Float(_)
            | toml::Value::Datetime(_)
            | toml::Value::Array(_)
            | toml::Value::Table(_) => None,
        }
    }

    /// Whether the shell is a login shell.
    ///
    /// A `login` that is none of the three is refused before it gets
    /// here (see `FluxConfig::usable_or`); one that got here all the
    /// same was not checked, which is a bug: it is logged, and read
    /// as `"auto"`.
    #[must_use]
    pub fn login(&self) -> Login {
        let Some(login) = self.login_as_written() else {
            log::error!(
                "[shell] login is {}, none of \"auto\", true and false, and was not refused when the config was read; taken as \"auto\"",
                self.login
            );
            return Login::Auto;
        };
        login
    }
}
