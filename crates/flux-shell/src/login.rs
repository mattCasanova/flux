//! Whether a pane's shell is started as a login shell.
//!
//! A login shell reads its login files: zsh `.zprofile` and
//! `.zlogin`, bash `.bash_profile`, others `.profile`. On macOS that
//! is where the search path is set up (Homebrew's line goes in
//! `.zprofile`), and Terminal.app and iTerm2 start every shell as
//! one; a shell that is not would lack what the user's other
//! terminals have. On Linux the session logged in already, the
//! login files were read then, and GNOME Terminal and Alacritty
//! start a plain interactive shell.
//!
//! Every shell is told the same way, zsh, bash, fish and one Flux
//! knows nothing of alike: it is started under its own name with
//! `-` before it (`-zsh`). No shell needs an argument for it, so
//! none is passed.

/// What `[shell] login` in the config says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Login {
    /// As the system's own terminals do: a login shell on macOS, not
    /// one anywhere else.
    #[default]
    Auto,
    /// Always a login shell.
    Always,
    /// Never one.
    Never,
}

impl Login {
    /// Whether the shell is started as a login shell, on macOS
    /// (`macos`) or on another system.
    #[must_use]
    pub const fn on(self, macos: bool) -> bool {
        match self {
            Self::Auto => macos,
            Self::Always => true,
            Self::Never => false,
        }
    }

    /// Whether the shell is started as a login shell on the system
    /// Flux was built for.
    #[must_use]
    pub const fn here(self) -> bool {
        self.on(cfg!(target_os = "macos"))
    }
}

#[cfg(test)]
mod tests {
    use super::Login;

    /// Left to itself Flux does as the system's terminals do; told,
    /// it does as told on every system.
    #[test]
    fn a_shell_is_a_login_shell_on_macos_and_where_the_config_says() {
        let on = |login: Login| (login.on(true), login.on(false));
        assert_eq!(on(Login::Auto), (true, false), "macOS, another system");
        assert_eq!(on(Login::Always), (true, true));
        assert_eq!(on(Login::Never), (false, false));
        assert_eq!(Login::default(), Login::Auto);
    }

    #[test]
    fn here_is_the_system_flux_was_built_for() {
        let macos = cfg!(target_os = "macos");
        assert_eq!(Login::Auto.here(), macos);
        assert!(Login::Always.here());
        assert!(!Login::Never.here());
    }
}
