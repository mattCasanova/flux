//! Tests of what a number typed into a setting is held to: its
//! range, and the characters it takes.

use crate::settings::{Change, Setting, Value};

/// What typed text asks of each number: its own range, whole lines
/// for the scrollback, and the line height's range is the config
/// file's.
#[test]
fn a_typed_number_is_held_to_its_settings_range() {
    let float = |setting, value| {
        Ok(Change {
            setting,
            value: Value::Float(value),
        })
    };
    let (least, most) = crate::config::LINE_HEIGHT;
    assert_eq!((least, most), (0.5, 4.0));
    for (setting, text, want) in [
        (Setting::LineHeight, "0.5", float(Setting::LineHeight, 0.5)),
        (Setting::LineHeight, " 4 ", float(Setting::LineHeight, 4.0)),
        (
            Setting::LineHeight,
            "1.01",
            float(Setting::LineHeight, 1.01),
        ),
        (
            Setting::LineHeight,
            "0.49",
            Err("line height is 0.5 to 4".into()),
        ),
        (
            Setting::LineHeight,
            "4.01",
            Err("line height is 0.5 to 4".into()),
        ),
        (
            Setting::LineHeight,
            "",
            Err("line height is 0.5 to 4".into()),
        ),
        (
            Setting::LineHeight,
            "nan",
            Err("line height is 0.5 to 4".into()),
        ),
    ] {
        assert_eq!(setting.typed(text), want, "{setting:?} {text:?}");
    }
}

/// A typed number is held to what the config file takes for its
/// setting, not to where + and − stop, and the scrollback to whole
/// lines. A row takes only the characters its value can
/// hold.
#[test]
fn each_number_names_its_own_range_and_takes_its_own_characters() {
    let refused = |range: &str| Err(range.to_string());
    let number = |setting, value| {
        Ok(Change {
            setting,
            value: Value::Float(value),
        })
    };
    let lines = |value| {
        Ok(Change {
            setting: Setting::ScrollbackLines,
            value: Value::Int(value),
        })
    };
    for (setting, text, want) in [
        (Setting::FontSize, "13.5", number(Setting::FontSize, 13.5)),
        (Setting::FontSize, "60", number(Setting::FontSize, 60.0)),
        (Setting::FontSize, "3.99", refused("text size is 4 to 200")),
        (Setting::FontSize, "201", refused("text size is 4 to 200")),
        (
            Setting::UiSize,
            "25",
            refused("interface text size is 9 to 24"),
        ),
        (Setting::Padding, "400", number(Setting::Padding, 400.0)),
        (Setting::Padding, "401", refused("padding is 0 to 400")),
        (
            Setting::SidebarWidth,
            "59",
            refused("sidebar width is 60 to 2000"),
        ),
        (Setting::ScrollbackLines, "2500", lines(2500)),
        (Setting::ScrollbackLines, "0", lines(0)),
        (Setting::ScrollbackLines, "10000000", lines(10_000_000)),
        (
            Setting::ScrollbackLines,
            "2500.5",
            refused("scrollback is 0 to 10000000"),
        ),
        (
            Setting::ScrollbackLines,
            "10000001",
            refused("scrollback is 0 to 10000000"),
        ),
    ] {
        assert_eq!(setting.typed(text), want, "{setting:?} {text:?}");
    }
    assert!(Setting::ScrollbackLines.takes("10", '0'));
    assert!(!Setting::ScrollbackLines.takes("10", '.'), "whole lines");
    assert!(Setting::LineHeight.takes("1", '.'));
    assert!(!Setting::LineHeight.takes("1.", '.'), "one point");
    assert!(!Setting::LineHeight.takes("1.05", '5'), "two decimals");
    assert!(
        Setting::FontFamily.takes("Menlo", ' '),
        "a name takes anything"
    );
}
