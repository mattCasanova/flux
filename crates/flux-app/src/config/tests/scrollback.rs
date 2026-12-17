//! `[scrollback] scrolled_background`: what each value gives the
//! window's edge while the view is scrolled up.

use super::*;
use flux_testlog::{at, logged};
use flux_types::{Color, ResolvedTheme, UiColors};

/// The shipped config with its `scrolled_background` comment line
/// made `line`.
fn with_tint(line: &str) -> FluxConfig {
    let shipped = "# scrolled_background = \"theme\"";
    assert!(DEFAULT_CONFIG_TOML.contains(shipped));
    FluxConfig::from_str_for_test(&DEFAULT_CONFIG_TOML.replacen(shipped, line, 1)).unwrap()
}

/// Chrome whose own scrolled tint is `#405060`.
fn chrome() -> UiColors {
    let mut ui = ResolvedTheme::default().ui;
    ui.scrolled_bg = Color::from_hex("#405060").unwrap();
    ui
}

/// Left out: no tint. "theme": the theme's own. A hex: that color.
/// None of them is warned of, by `tint` or when taken in.
#[test]
fn each_scrolled_background_gives_the_tint_it_names() {
    for (line, want) in [
        ("", None),
        ("scrolled_background = \"theme\"", Some("#405060")),
        ("scrolled_background = \"#2a2f45\"", Some("#2a2f45")),
    ] {
        let config = with_tint(line);
        let (tint, log) = logged(|| {
            config.scrollback.say_if_neither();
            config.scrollback.tint(&chrome())
        });
        assert_eq!(tint, want.and_then(Color::from_hex), "{line:?}");
        assert!(log.is_empty(), "{line:?}: {log:?}");
    }
}

/// A value that is neither "theme" nor a color gives no tint. It is
/// warned of, by name, when taken in, and not each time the tint is
/// asked for.
#[test]
fn a_scrolled_background_that_is_neither_is_warned_of_by_name() {
    for value in ["themes", "blue", "#12"] {
        let config = with_tint(&format!("scrolled_background = \"{value}\""));
        let (tint, log) = logged(|| config.scrollback.tint(&chrome()));
        assert_eq!(tint, None, "{value}");
        assert!(log.is_empty(), "{value}: {log:?}");
        let ((), log) = logged(|| config.scrollback.say_if_neither());
        let said = format!("invalid [scrollback] scrolled_background {value:?}");
        assert_eq!(at(&log, log::Level::Warn), [said.as_str()]);
    }
}
