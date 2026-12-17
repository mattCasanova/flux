//! `[accessibility] enabled`: on as shipped, off when it says so.

use super::*;

/// The shipped config with its `[accessibility]` table cut out, or
/// with `enabled` saying `value`.
fn with_accessibility(value: Option<&str>) -> FluxConfig {
    let table = DEFAULT_CONFIG_TOML.find("[accessibility]").unwrap();
    let next = DEFAULT_CONFIG_TOML.find("[keys]").unwrap();
    let mut text = DEFAULT_CONFIG_TOML.to_string();
    let lines = match value {
        Some(value) => format!("[accessibility]\nenabled = {value}\n\n"),
        None => String::new(),
    };
    text.replace_range(table..next, &lines);
    toml::from_str(&text).unwrap()
}

/// As shipped the window is offered to accessibility clients, and so
/// it is for a config written before the table was there; `false`
/// turns it off. Nothing about it is refused.
#[test]
fn accessibility_is_on_as_shipped_and_off_when_it_says_so() {
    assert!(shipped().accessibility.enabled);
    assert_eq!(
        DEFAULT_CONFIG_TOML.matches("[accessibility]\n").count(),
        1,
        "the shipped file has the table, with its key"
    );
    for (value, enabled) in [(None, true), (Some("true"), true), (Some("false"), false)] {
        let config = with_accessibility(value);
        assert_eq!(config.accessibility.enabled, enabled, "{value:?}");
        assert_eq!(config.usable_or(&shipped()).1, [""; 0], "{value:?}");
    }
}
