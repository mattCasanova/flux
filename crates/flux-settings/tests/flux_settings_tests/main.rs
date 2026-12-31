// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::sync::Arc;

use flux_config::{
    Config, Cursor, CursorStyle, Font, FontStyle, FontWeight, Scrollback, Sidebar, Theme, Ui,
    Window,
};
use flux_font::Families;
use flux_math::Padding;
use flux_settings::{
    Change, Control, Has, Outcome, Part, Place, Row, SECTIONS, Setting, is_number, takes, typed,
};
use flux_testlog::{at, logged};
use flux_theme::{DEFAULT_THEME, Slot, ThemeListed, Themes};
use log::Level;

mod color;
mod fonts;
mod theme;
mod weight;

// Every row but the colors of a theme, which have tests of their own
// (`color.rs`).
const ALL: [Setting; 26] = [
    Setting::TextSize,
    Setting::Font,
    Setting::AllFonts,
    Setting::LineHeight,
    Setting::Bold,
    Setting::Italic,
    Setting::PaddingAcross,
    Setting::PaddingDown,
    Setting::BoldIsBright,
    Setting::InputColor,
    Setting::CompletionHidden,
    Setting::CursorUnderline,
    Setting::CursorBlink,
    Setting::Theme,
    Setting::SidebarShown,
    Setting::SidebarRail,
    Setting::SidebarWidth,
    Setting::SidebarAnimate,
    Setting::FooterShown,
    Setting::FooterMuted,
    Setting::RestoreTabs,
    Setting::Scrollback,
    Setting::ProgramsCopy,
    Setting::InterfaceSize,
    Setting::InterfaceFont,
    Setting::InterfaceWeight,
];

fn listed(name: &str) -> ThemeListed {
    let loaded = Themes::built_in().load(name);
    let loaded = loaded.unwrap_or_else(|error| panic!("{name}: {error}"));
    ThemeListed {
        name: name.to_owned(),
        title: loaded.title,
        theme: loaded.theme,
    }
}

// Four families installed, two of them monospace.
fn installed() -> Families {
    let named = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    Families {
        every: named(&["Avenir", "Courier", "Helvetica", "Menlo"]),
        monospace: named(&["Courier", "Menlo"]),
    }
}

// A window that runs on `config`, drawn in Flux's own theme, with three
// themes to pick from.
fn has(config: &Config) -> Has {
    Has {
        config: config.clone(),
        theme: listed(DEFAULT_THEME).theme,
        themes: ["tokyo-night-storm", "nord", "dracula"].map(listed).into(),
        fonts: Arc::new(installed()),
    }
}

fn rows(section: usize, config: &Config) -> Vec<Row> {
    flux_settings::rows(section, &has(config))
}

fn pressed(setting: Setting, part: Part, config: &Config) -> Outcome {
    flux_settings::pressed(setting, part, &has(config))
}

// No value is the default settings', and the two paddings differ: a row
// that read the default, or the other padding, would show another.
fn settings() -> Config {
    let defaults = Config::default();
    Config {
        font: Font {
            family: "Courier".to_owned(),
            size: 15.0,
            weight: FontWeight::Bold,
            style: FontStyle::Normal,
            line_height: 1.35,
        },
        window: Window {
            padding: Padding::new(6.0, 12.0),
            ..defaults.window
        },
        sidebar: Sidebar {
            shown: false,
            rail: true,
            animate: false,
            width: 310.0,
        },
        theme: Theme {
            bold_is_bright: false,
            ..defaults.theme
        },
        cursor: Cursor {
            style: CursorStyle::Underline,
            blink: true,
        },
        scrollback: Scrollback { lines: 5_000 },
        ui: Ui {
            font_size: 16.0,
            ..defaults.ui
        },
        ..defaults
    }
}

fn with_text_size(size: f32) -> Config {
    let mut config = settings();
    config.font.size = size;
    config
}

fn control_of(setting: Setting, config: &Config) -> Control {
    (0..SECTIONS.len())
        .flat_map(|section| rows(section, config))
        .find(|row| row.setting == setting)
        .map_or_else(|| panic!("{setting:?} is on no section"), |row| row.control)
}

fn stepper(number: &str) -> Control {
    Control::Stepper(number.to_owned())
}

struct Case {
    setting: Setting,
    shows: Control,
    press: Part,
    sets: Change,
    line: &'static str,
    then_shows: Control,
}

fn case(
    setting: Setting,
    [shows, then_shows]: [Control; 2],
    press: Part,
    sets: Change,
    line: &'static str,
) -> Case {
    Case {
        setting,
        shows,
        press,
        sets,
        line,
        then_shows,
    }
}

fn numbers() -> Vec<Case> {
    vec![
        case(
            Setting::TextSize,
            [stepper("15"), stepper("16")],
            Part::More,
            Change::TextSize(16.0),
            "[font] size = 16",
        ),
        case(
            Setting::LineHeight,
            [stepper("1.35"), stepper("1.4")],
            Part::More,
            Change::LineHeight(1.4),
            "[font] line_height = 1.4",
        ),
        case(
            Setting::PaddingAcross,
            [stepper("6"), stepper("4")],
            Part::Less,
            Change::PaddingAcross(4.0),
            "[window] padding_horizontal = 4",
        ),
        case(
            Setting::PaddingDown,
            [stepper("12"), stepper("14")],
            Part::More,
            Change::PaddingDown(14.0),
            "[window] padding_vertical = 14",
        ),
        case(
            Setting::SidebarWidth,
            [stepper("310"), stepper("300")],
            Part::Less,
            Change::SidebarWidth(300.0),
            "[sidebar] width = 300",
        ),
        case(
            Setting::Scrollback,
            [stepper("5000"), stepper("6000")],
            Part::More,
            Change::Scrollback(6_000),
            "[scrollback] lines = 6000",
        ),
        case(
            Setting::InterfaceSize,
            [stepper("16"), stepper("15")],
            Part::Less,
            Change::InterfaceSize(15.0),
            "[ui] font_size = 15",
        ),
    ]
}

// Those of a pane's box and of what its programs may do, which are on where
// the file does not say, and the cursor's blink.
fn more_toggles() -> [Case; 7] {
    let showing = [Control::Toggle(true), Control::Toggle(false)];
    [
        case(
            Setting::InputColor,
            showing.clone(),
            Part::Control,
            Change::InputColor(false),
            "[input] color = false",
        ),
        case(
            Setting::CompletionHidden,
            showing,
            Part::Less,
            Change::CompletionHidden(false),
            "[completion] show_hidden = false",
        ),
        case(
            Setting::CursorBlink,
            [Control::Toggle(true), Control::Toggle(false)],
            Part::Less,
            Change::CursorBlink(false),
            "[cursor] blink = false",
        ),
        case(
            Setting::ProgramsCopy,
            [Control::Toggle(true), Control::Toggle(false)],
            Part::Control,
            Change::ProgramsCopy(false),
            "[terminal] osc52_write = false",
        ),
        case(
            Setting::RestoreTabs,
            [Control::Toggle(true), Control::Toggle(false)],
            Part::Control,
            Change::RestoreTabs(false),
            "[session] restore = false",
        ),
        case(
            Setting::FooterShown,
            [Control::Toggle(true), Control::Toggle(false)],
            Part::Control,
            Change::FooterShown(false),
            "[footer] show = false",
        ),
        case(
            Setting::FooterMuted,
            [Control::Toggle(false), Control::Toggle(true)],
            Part::Control,
            Change::FooterMuted(true),
            "[footer] muted = true",
        ),
    ]
}

fn toggles() -> Vec<Case> {
    let (on, off) = (Control::Toggle(true), Control::Toggle(false));
    vec![
        case(
            Setting::Bold,
            [on.clone(), off.clone()],
            Part::Control,
            Change::Bold(false),
            "[font] weight = \"normal\"",
        ),
        case(
            Setting::Italic,
            [off.clone(), on.clone()],
            Part::Body,
            Change::Italic(true),
            "[font] style = \"italic\"",
        ),
        case(
            Setting::AllFonts,
            [off.clone(), on.clone()],
            Part::Control,
            Change::AllFonts(true),
            "[ui] all_fonts = true",
        ),
        case(
            Setting::BoldIsBright,
            [off.clone(), on.clone()],
            Part::More,
            Change::BoldIsBright(true),
            "[theme] bold_is_bright = true",
        ),
        case(
            Setting::CursorUnderline,
            [on.clone(), off.clone()],
            Part::Less,
            Change::CursorUnderline(false),
            "[cursor] style = \"block\"",
        ),
        case(
            Setting::SidebarShown,
            [off.clone(), on.clone()],
            Part::Control,
            Change::SidebarShown(true),
            "[sidebar] visible = true",
        ),
        case(
            Setting::SidebarRail,
            [on.clone(), off.clone()],
            Part::Control,
            Change::SidebarRail(false),
            "[sidebar] rail = false",
        ),
        case(
            Setting::SidebarAnimate,
            [off, on],
            Part::Control,
            Change::SidebarAnimate(true),
            "[sidebar] animate = true",
        ),
    ]
}

#[test]
fn every_number_and_toggle_shows_its_value_and_a_press_sets_it_in_the_window_and_the_file() {
    let cases = numbers().into_iter().chain(toggles()).chain(more_toggles());
    let cases: Vec<Case> = cases.collect();
    let covered: Vec<Setting> = cases.iter().map(|case| case.setting).collect();
    for setting in ALL {
        // Each of the four has tests of its own.
        let is_another_kind = [
            Setting::Font,
            Setting::Theme,
            Setting::InterfaceFont,
            Setting::InterfaceWeight,
        ]
        .contains(&setting);
        assert!(
            is_another_kind || covered.contains(&setting),
            "{setting:?} has no case"
        );
    }
    for case in cases {
        let setting = case.setting;
        let mut config = settings();
        assert_eq!(control_of(setting, &config), case.shows, "{setting:?}");
        let outcome = pressed(setting, case.press, &config);
        assert_eq!(outcome, Outcome::Set(case.sets.clone()), "{setting:?}");
        assert_eq!(case.sets.setting(), setting);
        assert_eq!(
            case.sets
                .line()
                .map_or_else(String::new, |line| line.to_string()),
            case.line
        );

        let before = config.clone();
        case.sets.put_in(&mut config);
        assert_eq!(control_of(setting, &config), case.then_shows, "{setting:?}");
        for other in ALL.into_iter().filter(|other| *other != setting) {
            assert_eq!(
                control_of(other, &config),
                control_of(other, &before),
                "setting {setting:?} changed {other:?}"
            );
        }
    }
}

#[test]
fn a_toggle_asked_for_what_it_is_changes_nothing() {
    let config = settings();
    assert_eq!(
        pressed(Setting::Bold, Part::More, &config),
        Outcome::Nothing
    );
    assert_eq!(
        pressed(Setting::Bold, Part::Less, &config),
        Outcome::Set(Change::Bold(false))
    );
    assert_eq!(
        pressed(Setting::Italic, Part::Less, &config),
        Outcome::Nothing
    );
    assert_eq!(
        pressed(Setting::Italic, Part::More, &config),
        Outcome::Set(Change::Italic(true))
    );
}

#[test]
fn a_press_on_a_number_begins_typing_over_it_and_on_its_row_does_nothing() {
    let config = settings();
    assert_eq!(
        pressed(Setting::TextSize, Part::Control, &config),
        Outcome::Edit("15".to_owned())
    );
    assert_eq!(
        pressed(Setting::LineHeight, Part::Control, &config),
        Outcome::Edit("1.35".to_owned())
    );
    assert_eq!(
        pressed(Setting::TextSize, Part::Body, &config),
        Outcome::Nothing
    );
}

#[test]
fn the_buttons_stop_at_their_ends_and_say_nothing_there() {
    let more = |size| pressed(Setting::TextSize, Part::More, &with_text_size(size));
    let less = |size| pressed(Setting::TextSize, Part::Less, &with_text_size(size));
    assert_eq!(more(47.0), Outcome::Set(Change::TextSize(48.0)));
    assert_eq!(more(48.0), Outcome::Nothing);
    assert_eq!(more(47.5), Outcome::Set(Change::TextSize(48.0)));
    assert_eq!(less(7.0), Outcome::Set(Change::TextSize(6.0)));
    assert_eq!(less(6.0), Outcome::Nothing);
    assert_eq!(
        more(14.5),
        Outcome::Set(Change::TextSize(15.5)),
        "off the grid"
    );
}

// The file takes 4 to 200 points and the buttons stop at 6 and 48.
#[test]
fn a_number_typed_past_the_buttons_is_stepped_toward_them_and_never_pulled_back() {
    let more = |size| pressed(Setting::TextSize, Part::More, &with_text_size(size));
    let less = |size| pressed(Setting::TextSize, Part::Less, &with_text_size(size));
    assert_eq!(less(100.0), Outcome::Set(Change::TextSize(99.0)));
    assert_eq!(
        more(100.0),
        Outcome::Refused("text size is above 48, where + stops".to_owned())
    );
    assert_eq!(more(4.0), Outcome::Set(Change::TextSize(5.0)));
    assert_eq!(
        less(4.0),
        Outcome::Refused("text size is below 6, where − stops".to_owned())
    );
}

#[test]
fn a_typed_number_is_taken_as_far_as_the_file_takes_it_and_else_refused_with_the_range() {
    let refused = Err("text size is 4 to 200".to_owned());
    assert_eq!(typed(Setting::TextSize, "20"), Ok(Change::TextSize(20.0)));
    assert_eq!(typed(Setting::TextSize, " 4 "), Ok(Change::TextSize(4.0)));
    assert_eq!(typed(Setting::TextSize, "12.5"), Ok(Change::TextSize(12.5)));
    assert_eq!(typed(Setting::TextSize, "200"), Ok(Change::TextSize(200.0)));
    assert_eq!(typed(Setting::TextSize, "3.99"), refused);
    assert_eq!(typed(Setting::TextSize, "201"), refused);
    assert_eq!(typed(Setting::TextSize, "big"), refused);
    assert_eq!(typed(Setting::TextSize, ""), refused);
    assert_eq!(typed(Setting::TextSize, "inf"), refused);
    assert_eq!(typed(Setting::TextSize, "NaN"), refused);
}

#[test]
fn a_count_of_lines_is_whole_and_may_be_none() {
    let refused = Err("scrollback is 0 to 10000000".to_owned());
    assert_eq!(typed(Setting::Scrollback, "0"), Ok(Change::Scrollback(0)));
    assert_eq!(
        typed(Setting::Scrollback, "2500"),
        Ok(Change::Scrollback(2_500))
    );
    assert_eq!(
        typed(Setting::Scrollback, "10000000"),
        Ok(Change::Scrollback(10_000_000))
    );
    assert_eq!(typed(Setting::Scrollback, "2500.5"), refused);
    assert_eq!(typed(Setting::Scrollback, "10000001"), refused);
    assert_eq!(typed(Setting::Scrollback, "-1"), refused);
}

#[test]
fn a_toggle_is_not_typed() {
    assert_eq!(
        typed(Setting::Bold, "yes"),
        Err("Bold is not typed".to_owned())
    );
}

#[test]
fn a_number_takes_digits_and_a_point_a_count_no_point_and_a_list_nothing() {
    assert!(takes(Setting::TextSize, '7'));
    assert!(takes(Setting::TextSize, '.'));
    assert!(!takes(Setting::TextSize, 'x'));
    assert!(!takes(Setting::TextSize, '-'));
    assert!(takes(Setting::Scrollback, '7'));
    assert!(!takes(Setting::Scrollback, '.'));
    assert!(!takes(Setting::Font, 'x'), "picked from a list");
    assert!(!takes(Setting::InterfaceFont, 'x'));
    assert!(!takes(Setting::Bold, 'x'));
    assert!(!takes(Setting::Theme, 'x'));
}

#[test]
fn the_numbers_are_the_seven_with_a_stepper() {
    for setting in ALL {
        let has_a_stepper = matches!(control_of(setting, &settings()), Control::Stepper(_));
        assert_eq!(is_number(setting), has_a_stepper, "{setting:?}");
    }
    assert_eq!(ALL.into_iter().filter(|one| is_number(*one)).count(), 7);
}

#[test]
fn every_setting_is_a_row_of_one_section_and_has_a_name_of_its_own_and_a_second_line() {
    let names: Vec<&str> = SECTIONS.iter().map(|section| section.name).collect();
    assert_eq!(
        names,
        [
            "Appearance",
            "Theme and colors",
            "Sidebar",
            "Footer",
            "Session",
            "Interface"
        ]
    );
    // The page changes size under the pointer as the first changes, so no
    // other row is over it for the next press to land on.
    assert_eq!(
        SECTIONS[5].rows,
        [
            Setting::InterfaceSize,
            Setting::InterfaceFont,
            Setting::InterfaceWeight
        ]
    );
    for setting in ALL {
        let sections = SECTIONS
            .iter()
            .filter(|section| section.rows.contains(&setting))
            .count();
        assert_eq!(sections, 1, "{setting:?}");
        assert!(!setting.label().is_empty() && !setting.detail().is_empty());
        let same_name = ALL
            .into_iter()
            .filter(|other| other.label() == setting.label())
            .count();
        assert_eq!(same_name, 1, "{setting:?}");
    }
    let listed: usize = SECTIONS.iter().map(|section| section.rows.len()).sum();
    assert_eq!(listed, ALL.len() + Slot::COUNT);
}

#[test]
fn a_sections_rows_are_its_settings_in_order_and_a_section_that_is_not_there_has_none() {
    let config = settings();
    for (index, section) in SECTIONS.iter().enumerate() {
        let shown: Vec<Setting> = rows(index, &config).iter().map(|row| row.setting).collect();
        assert_eq!(shown, section.rows);
    }
    let (none, said) = logged(|| rows(SECTIONS.len(), &config));
    assert_eq!(none, []);
    assert_eq!(
        at(&said, Level::Error),
        ["the settings page has no section 6: no rows are shown"]
    );
}

// The last row of "Appearance", the section a page opens on.
fn last() -> usize {
    SECTIONS[0].rows.len() - 1
}

#[test]
fn the_keys_row_moves_by_rows_stops_at_both_ends_and_stays_on_screen() {
    let mut place = Place::default();
    assert_eq!(
        (place.section(), place.focus(), place.first_row()),
        (0, None, 0)
    );
    assert_eq!(place.setting_in_focus(), None);

    place.focus_down(1, 4);
    assert_eq!(place.focus(), Some(0), "from none, the first");
    assert_eq!(place.setting_in_focus(), Some(Setting::TextSize));
    place.focus_down(1, 4);
    place.focus_down(1, 4);
    place.focus_down(1, 4);
    assert_eq!((place.focus(), place.first_row()), (Some(3), 0));
    place.focus_down(1, 4);
    assert_eq!((place.focus(), place.first_row()), (Some(4), 1), "scrolled");
    place.focus_down(4, 4);
    assert_eq!((place.focus(), place.first_row()), (Some(8), 5));
    let last = last();
    let at_the_foot = (Some(last), last - 3);
    place.focus_down(99, 4);
    assert_eq!((place.focus(), place.first_row()), at_the_foot);
    place.focus_down(4, 4);
    assert_eq!((place.focus(), place.first_row()), at_the_foot, "the last");
    assert_eq!(place.setting_in_focus(), SECTIONS[0].rows.last().copied());

    place.focus_up(1, 4);
    assert_eq!(
        (place.focus(), place.first_row()),
        (Some(last - 1), last - 3)
    );
    place.focus_up(4, 4);
    let scrolled = (Some(last - 5), last - 5);
    assert_eq!((place.focus(), place.first_row()), scrolled, "scrolled");
    place.focus_up(99, 4);
    assert_eq!(
        (place.focus(), place.first_row()),
        (Some(0), 0),
        "the first"
    );

    let mut from_none = Place::default();
    from_none.focus_up(1, 4);
    assert_eq!(
        (from_none.focus(), from_none.first_row()),
        at_the_foot,
        "from none, the last"
    );
}

#[test]
fn the_page_scrolls_by_rows_and_stops_with_its_last_row_at_the_foot() {
    let mut place = Place::default();
    place.scroll_down(2, 4);
    assert_eq!(place.first_row(), 2);
    place.scroll_down(99, 4);
    assert_eq!(place.first_row(), last() - 3);
    place.scroll_up(1);
    assert_eq!(place.first_row(), last() - 4);
    place.scroll_up(99);
    assert_eq!(place.first_row(), 0);
    place.scroll_down(1, 20);
    assert_eq!(place.first_row(), 0, "all of it fits");
    assert_eq!(place.focus(), None, "a scroll moves no focus");
}

#[test]
fn a_section_is_shown_from_its_top_and_the_sections_go_round() {
    let mut place = Place::default();
    place.focus_down(6, 4);
    place.show_section(1);
    assert_eq!(
        (place.section(), place.focus(), place.first_row()),
        (1, None, 0)
    );
    assert_eq!(place.rows(), SECTIONS[1].rows);
    place.next_section();
    place.next_section();
    place.next_section();
    place.next_section();
    assert_eq!(place.section(), 5);
    place.next_section();
    assert_eq!(place.section(), 0, "round to the first");
    place.previous_section();
    assert_eq!(place.section(), 5, "and back to the last");
    place.show_section(99);
    assert_eq!(place.section(), 5, "no further than the last");
}

#[test]
fn a_row_pressed_has_the_keys_and_the_page_stays_where_it_is() {
    let mut place = Place::default();
    place.scroll_down(2, 4);
    place.focus_on_row(4);
    assert_eq!((place.focus(), place.first_row()), (Some(4), 2));
    assert_eq!(place.setting_in_focus(), Some(Setting::Bold));
    place.focus_on_row(99);
    assert_eq!(place.focus(), Some(last()), "no further than the last");
}
