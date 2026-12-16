//! Tests of the settings page's content.

use flux_renderer::{Control, RowPart};
use flux_types::ResolvedTheme;

use super::*;

fn config() -> FluxConfig {
    toml::from_str(include_str!("../../../../resources/default-config.toml"))
        .expect("the shipped default config parses")
}

/// Every value row says where it lives in the file, and that
/// place exists in the shipped config: a row cannot write a key
/// the config does not read.
#[test]
fn every_value_setting_names_a_real_config_key() {
    let shipped: toml::Table =
        toml::from_str(include_str!("../../../../resources/default-config.toml")).unwrap();
    for (_, rows) in sections() {
        for setting in rows {
            let change_keys = match setting.place() {
                Some(place) => vec![place],
                None => continue,
            };
            for (table, key) in change_keys {
                let found = shipped
                    .get(table)
                    .and_then(|t| t.as_table())
                    .is_some_and(|t| t.contains_key(key));
                assert!(
                    found,
                    "{setting:?}: [{table}] {key} is not in the default config"
                );
            }
        }
    }
}

#[test]
fn each_setting_is_listed_once() {
    let all: Vec<Setting> = sections().into_iter().flat_map(|(_, rows)| rows).collect();
    for setting in &all {
        assert_eq!(
            all.iter().filter(|s| *s == setting).count(),
            1,
            "{setting:?}"
        );
    }
}

#[test]
fn a_toggle_flips_and_a_change_lands_in_the_config() {
    let mut config = config();
    let was = config.session.restore;
    let Outcome::Set(change) =
        Setting::RestoreTabs.pressed(RowPart::Control, &config, &ResolvedTheme::default())
    else {
        panic!("a toggle press sets a value");
    };
    assert_eq!(change.value, Value::Bool(!was));
    assert!(change.apply(&mut config));
    assert_eq!(config.session.restore, !was);
    assert_eq!(
        Setting::RestoreTabs.control(&config, "", &ResolvedTheme::default(), None),
        Control::Toggle(!was)
    );
}

#[test]
fn a_stepper_moves_by_its_step_and_stops_at_its_ends() {
    let mut config = config();
    config.font.size = 14.0;
    let press = |part, config: &FluxConfig| {
        Setting::FontSize.pressed(part, config, &ResolvedTheme::default())
    };
    assert_eq!(
        press(RowPart::More, &config),
        Outcome::Set(Change {
            setting: Setting::FontSize,
            value: Value::Float(15.0)
        })
    );
    assert_eq!(press(RowPart::Body, &config), Outcome::Nothing);
    assert_eq!(
        press(RowPart::Control, &config),
        Outcome::Edit("14".into()),
        "a press on the number opens it"
    );
    config.font.size = 48.0;
    assert_eq!(
        press(RowPart::More, &config),
        Outcome::Nothing,
        "at the top"
    );
    config.font.size = 6.0;
    assert_eq!(
        press(RowPart::Less, &config),
        Outcome::Nothing,
        "at the bottom"
    );
    // A size between steps moves one step from where it is.
    config.font.size = 13.5;
    let Outcome::Set(change) = press(RowPart::More, &config) else {
        panic!()
    };
    assert_eq!(change.value, Value::Float(14.5));
    // A step that would pass an end stops on it.
    config.font.size = 47.5;
    let Outcome::Set(change) = press(RowPart::More, &config) else {
        panic!()
    };
    assert_eq!(change.value, Value::Float(48.0));
}

/// Twenty presses up and twenty down of a 0.05 step land exactly
/// where they began, and never show a number like 1.2500001.
#[test]
fn small_steps_do_not_drift() {
    let mut config = config();
    config.font.line_height = 1.2;
    let mut press = |part| {
        if let Outcome::Set(change) =
            Setting::LineHeight.pressed(part, &config, &ResolvedTheme::default())
        {
            assert!(change.apply(&mut config));
        }
        let Control::Stepper(shown) =
            Setting::LineHeight.control(&config, "", &ResolvedTheme::default(), None)
        else {
            panic!()
        };
        assert!(shown.len() <= 4, "shown as {shown}");
        shown
    };
    for _ in 0..20 {
        press(RowPart::More);
    }
    assert_eq!(press(RowPart::Body), "2.2");
    let mut last = String::new();
    for _ in 0..20 {
        last = press(RowPart::Less);
    }
    assert_eq!(last, "1.2");
}

#[test]
fn padding_is_one_number_and_two_keys() {
    let mut config = config();
    config.window.padding_horizontal = 10.0;
    config.window.padding_vertical = 4.0;
    let Outcome::Set(change) =
        Setting::Padding.pressed(RowPart::More, &config, &ResolvedTheme::default())
    else {
        panic!()
    };
    assert_eq!(change.keys().len(), 2);
    assert!(change.apply(&mut config));
    assert_eq!(
        (
            config.window.padding_horizontal,
            config.window.padding_vertical
        ),
        (12.0, 12.0)
    );
}

#[test]
fn typed_text_is_trimmed_and_an_empty_font_is_refused() {
    assert_eq!(
        Setting::FontFamily.typed("  Menlo "),
        Ok(Change {
            setting: Setting::FontFamily,
            value: Value::Text("Menlo".into())
        })
    );
    assert!(Setting::FontFamily.typed("   ").is_err());
    assert!(Setting::Theme.typed("12").is_err());
}

#[test]
fn the_keyboard_row_stays_in_view() {
    let mut state = SettingsState::default();
    let rows = state.rows().len();
    assert!(rows > 3, "more rows than fit, or this tests nothing");
    state.step(1, 3);
    assert_eq!((state.focus, state.first_row), (Some(0), 0));
    for _ in 0..rows + 4 {
        state.step(1, 3);
    }
    assert_eq!(
        (state.focus, state.first_row),
        (Some(rows - 1), rows - 3),
        "last row, scrolled"
    );
    state.step(-(num::i32_from_usize(rows) - 1), 3);
    assert_eq!((state.focus, state.first_row), (Some(0), 0));
    state.scroll(num::i32_from_usize(rows) + 4, 3);
    assert_eq!(state.first_row, rows - 3, "scrolling stops at the end");
    state.show_section(1);
    assert_eq!((state.focus, state.first_row), (None, 0));
}

#[test]
fn the_view_shows_what_is_being_typed() {
    let config = config();
    let state = SettingsState {
        typing: Some((Setting::FontFamily, "Menl".into())),
        ..SettingsState::default()
    };
    let page = state.view(
        &config,
        "Tokyo Night Storm",
        &ResolvedTheme::default(),
        "~/config.toml",
    );
    assert_eq!(page.heading, "Appearance");
    assert_eq!(
        page.rows[1].control,
        Control::Text {
            value: "Menl".into(),
            editing: true
        }
    );
    assert_eq!(page.footer, "~/config.toml");
}

/// The colors section leads with the theme, then one swatch per
/// color a theme can set, each showing the theme's own color.
#[test]
fn the_colors_section_has_a_swatch_for_every_slot() {
    let config = config();
    let theme = ResolvedTheme::default();
    let state = SettingsState {
        section: 1,
        typing: Some((Setting::Color(Slot::Base("red")), "#00ff".into())),
        ..SettingsState::default()
    };
    let page = state.view(&config, "Tokyo Night Storm", &theme, "");
    assert_eq!(page.heading, "Theme and colors");
    assert_eq!(
        page.rows[0].control,
        Control::Choice("Tokyo Night Storm".into())
    );
    assert_eq!(page.rows.len(), 1 + Slot::all().len());
    assert_eq!(page.rows[1].label, "Background");
    assert_eq!(
        page.rows[1].control,
        Control::Swatch {
            color: theme.background,
            hex: theme.background.to_hex(),
            editing: false
        }
    );
    // Being typed, and not yet a color: the swatch keeps the old one.
    let red = page.rows.iter().find(|row| row.label == "Red").unwrap();
    assert_eq!(
        red.control,
        Control::Swatch {
            color: theme.ansi[1],
            hex: "#00ff".into(),
            editing: true
        }
    );
}

#[test]
fn a_typed_color_must_be_a_hex_code() {
    let red = Setting::Color(Slot::Base("red"));
    assert!(red.typed("#12345").is_err());
    assert!(red.typed("tomato").is_err());
    assert_eq!(
        red.typed(" #FF8800 "),
        Ok(Change {
            setting: red,
            value: Value::Text("#FF8800".into())
        })
    );
    assert!(red.typed("ff880080").is_ok(), "eight digits, no #");
}

/// "Ask before quitting" is one of three: a press moves to the next
/// and round again, and each lands in the config as its word.
#[test]
fn ask_before_quitting_steps_through_its_three_answers() {
    let mut config = config();
    let theme = ResolvedTheme::default();
    let mut seen = Vec::new();
    for _ in 0..4 {
        let Control::Choice(shown) = Setting::ConfirmQuit.control(&config, "", &theme, None) else {
            panic!("a choice");
        };
        seen.push((config.window.confirm_quit.clone(), shown));
        let Outcome::Set(change) = Setting::ConfirmQuit.pressed(RowPart::Control, &config, &theme)
        else {
            panic!("a press on a choice sets a value");
        };
        assert!(change.apply(&mut config));
        assert_eq!(change.keys(), [("window", "confirm_quit")]);
    }
    let seen: Vec<(&str, &str)> = seen
        .iter()
        .map(|(word, shown)| (word.as_str(), shown.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("running", "While a command runs"),
            ("always", "Always"),
            ("never", "Never"),
            ("running", "While a command runs"),
        ]
    );
}

/// A number being typed shows in its stepper as a field, selected
/// or not; every other row is as it was.
#[test]
fn the_view_shows_a_number_being_typed_in_its_stepper() {
    let config = config();
    for selected in [true, false] {
        let state = SettingsState {
            typing: Some((Setting::LineHeight, "1.0".into())),
            all_selected: selected,
            ..SettingsState::default()
        };
        let page = state.view(&config, "", &ResolvedTheme::default(), "");
        assert_eq!(
            page.rows[2].control,
            Control::StepperTyping {
                value: "1.0".into(),
                selected
            }
        );
        assert_eq!(page.rows[0].control, Control::Stepper("14".into()));
    }
}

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

/// A number typed past where the buttons stop is stepped back
/// toward their range one step at a time, never jumped to its end;
/// the button that points away does nothing and says why. A change
/// to a scrollback the file would not take changes nothing.
#[test]
fn a_number_outside_the_buttons_range_only_steps_toward_it() {
    let theme = ResolvedTheme::default();
    let mut config = config();
    let size = |value| {
        Outcome::Set(Change {
            setting: Setting::FontSize,
            value: Value::Float(value),
        })
    };
    config.font.size = 60.0;
    assert_eq!(
        Setting::FontSize.pressed(RowPart::Less, &config, &theme),
        size(59.0)
    );
    assert_eq!(
        Setting::FontSize.pressed(RowPart::More, &config, &theme),
        Outcome::Refused("text size is above 48, where + stops".into())
    );
    config.font.size = 4.5;
    assert_eq!(
        Setting::FontSize.pressed(RowPart::More, &config, &theme),
        size(5.5)
    );
    assert_eq!(
        Setting::FontSize.pressed(RowPart::Less, &config, &theme),
        Outcome::Refused("text size is below 6, where − stops".into())
    );
    config.scrollback.lines = 0;
    let Outcome::Set(change) = Setting::ScrollbackLines.pressed(RowPart::More, &config, &theme)
    else {
        panic!("+ from no scrollback sets one");
    };
    assert_eq!(change.value, Value::Int(1000));
    for lines in [0, 10_000_000] {
        let typed = Setting::ScrollbackLines.typed(&lines.to_string()).unwrap();
        assert!(typed.apply(&mut config));
        assert_eq!(config.scrollback.lines, lines);
    }
    for bad in [-1, 10_000_001] {
        let change = Change {
            setting: Setting::ScrollbackLines,
            value: Value::Int(bad),
        };
        assert!(!change.apply(&mut config), "{bad}");
        assert_eq!(config.scrollback.lines, 10_000_000);
    }
}
