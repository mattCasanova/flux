//! `[shell] login`: what it may say, and what is done with a word
//! that is none of those.

use super::*;
use flux_shell::Login;
use flux_testlog::{at, logged};

/// The shipped config with its `login` line changed to say `value`.
fn with_login(value: &str) -> FluxConfig {
    let line = "login = \"auto\"";
    assert_eq!(DEFAULT_CONFIG_TOML.matches(line).count(), 1);
    toml::from_str(&DEFAULT_CONFIG_TOML.replace(line, &format!("login = {value}"))).unwrap()
}

/// As shipped the choice is left to the system; `true` and `false`
/// settle it. A config written before there was a `[shell]` table
/// reads as the shipped one does.
#[test]
fn login_is_auto_as_shipped_and_true_or_false_when_said() {
    let read = |config: &FluxConfig| logged(|| config.shell.login());
    for (value, login) in [
        ("\"auto\"", Login::Auto),
        ("true", Login::Always),
        ("false", Login::Never),
    ] {
        let config = with_login(value);
        assert_eq!(config.usable_or(&shipped()).1, [""; 0], "{value}");
        let (said, log) = read(&config);
        assert_eq!(said, login, "{value}");
        assert!(log.is_empty(), "{value}: {log:?}");
    }
    assert_eq!(read(&shipped()).0, Login::Auto);

    let table = DEFAULT_CONFIG_TOML.find("[shell]").unwrap();
    let next = DEFAULT_CONFIG_TOML.find("[scrollback]").unwrap();
    let mut older = DEFAULT_CONFIG_TOML.to_string();
    older.replace_range(table..next, "");
    let older: FluxConfig = toml::from_str(&older).unwrap();
    assert_eq!(older.shell, shipped().shell);
    assert_eq!(read(&older).0, Login::Auto);
}

/// A word that is none of the three does not stop the file being
/// read. It is refused by name, and the choice in force is kept:
/// the fallback's, not the shipped one.
#[test]
fn a_login_that_is_none_of_the_three_is_refused_and_the_one_in_force_kept() {
    let fallback = with_login("false");
    for (value, shown) in [
        ("\"yes\"", "\"yes\""),
        ("\"Auto\"", "\"Auto\""),
        ("\"true\"", "\"true\""),
        ("1", "1"),
    ] {
        let (usable, refused) = with_login(value).usable_or(&fallback);
        assert_eq!(
            refused,
            [format!(
                "[shell] login = {shown} is none of \"auto\", true and false; keeping false"
            )]
        );
        assert_eq!(usable.shell.login(), Login::Never, "{value}");
    }
}

/// `login` is reached only with a value `usable_or` let through.
/// One that got there unchecked is read as `"auto"`, and the log
/// says what it was: not a silent default.
#[test]
fn a_login_that_was_never_checked_is_logged_and_taken_as_auto() {
    let config = with_login("\"yes\"");
    let (login, log) = logged(|| config.shell.login());
    assert_eq!(login, Login::Auto);
    assert_eq!(
        at(&log, log::Level::Error),
        [
            "[shell] login is \"yes\", none of \"auto\", true and false, and was not refused when the config was read; taken as \"auto\""
        ]
    );
}
