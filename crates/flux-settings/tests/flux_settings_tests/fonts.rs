use std::sync::Arc;

use flux_config::Config;
use flux_font::Families;
use flux_settings::{Change, Choice, Control, Has, Outcome, Part, Setting, choices, chosen, typed};
use flux_testlog::{at, logged};
use log::Level;

use crate::{has, pressed, rows};

// Installed are Avenir, Courier, Helvetica and Menlo; Courier and Menlo
// are monospace.
fn on(terminal: &str, interface: &str) -> Config {
    let mut config = Config::default();
    terminal.clone_into(&mut config.font.family);
    interface.clone_into(&mut config.ui.font_family);
    config
}

fn shown(setting: Setting, config: &Config) -> Control {
    let section = if setting == Setting::Font { 0 } else { 5 };
    let all = rows(section, config);
    let row = all.iter().find(|row| row.setting == setting);
    row.map_or_else(
        || panic!("no row of {setting:?}"),
        |row| row.control.clone(),
    )
}

fn said(setting: Setting, config: &Config) -> Vec<(String, bool)> {
    let offered = choices(setting, &has(config));
    let pair = |choice: Choice| (choice.says, choice.is_current);
    offered.into_iter().map(pair).collect()
}

fn pairs(each: &[(&str, bool)]) -> Vec<(String, bool)> {
    each.iter()
        .map(|(says, is)| ((*says).to_owned(), *is))
        .collect()
}

#[test]
fn each_fonts_row_says_the_one_in_use_and_no_name_is_the_systems() {
    let config = on("Menlo", "");
    let says = |words: &str| Control::Choice(words.to_owned());
    assert_eq!(shown(Setting::Font, &config), says("Menlo"));
    assert_eq!(shown(Setting::InterfaceFont, &config), says("System"));
    let named = on("Menlo", "Avenir");
    assert_eq!(shown(Setting::InterfaceFont, &named), says("Avenir"));
}

#[test]
fn the_terminals_list_is_the_monospace_families_and_the_interfaces_every_one_after_the_systems() {
    let config = on("menlo", "Helvetica");
    for setting in [Setting::Font, Setting::InterfaceFont] {
        assert_eq!(pressed(setting, Part::Control, &config), Outcome::Choose);
        assert_eq!(pressed(setting, Part::Body, &config), Outcome::Nothing);
    }
    assert_eq!(
        said(Setting::Font, &config),
        pairs(&[("Courier", false), ("Menlo", true)]),
        "whatever its capitals"
    );
    assert_eq!(
        said(Setting::InterfaceFont, &config),
        pairs(&[
            ("System", false),
            ("Avenir", false),
            ("Courier", false),
            ("Helvetica", true),
            ("Menlo", false)
        ])
    );
}

// The file may name one that is not installed, or not monospace, and the
// list of what is installed comes after the window opens.
#[test]
fn the_font_in_use_is_offered_first_where_no_list_has_it() {
    let config = on("Avenir", "Papyrus");
    assert_eq!(
        said(Setting::Font, &config),
        pairs(&[("Avenir", true), ("Courier", false), ("Menlo", false)])
    );
    assert_eq!(
        said(Setting::InterfaceFont, &config)[..2],
        pairs(&[("System", false), ("Papyrus", true)])
    );
    let before_the_list = Has {
        fonts: Arc::new(Families::default()),
        ..has(&on("Menlo", ""))
    };
    let only = |setting| -> Vec<String> {
        let offered = choices(setting, &before_the_list);
        offered.into_iter().map(|choice| choice.says).collect()
    };
    assert_eq!(only(Setting::Font), ["Menlo"]);
    assert_eq!(only(Setting::InterfaceFont), ["System"]);
}

#[test]
fn one_picked_is_set_by_its_name_and_the_systems_by_none() {
    let config = on("Menlo", "Helvetica");
    let window = has(&config);
    let sets = |change| Outcome::Set(change);
    assert_eq!(
        chosen(Setting::Font, 0, &window),
        sets(Change::Font("Courier".to_owned()))
    );
    assert_eq!(chosen(Setting::Font, 1, &window), Outcome::Nothing);
    assert_eq!(
        chosen(Setting::InterfaceFont, 0, &window),
        sets(Change::InterfaceFont(String::new()))
    );
    assert_eq!(
        chosen(Setting::InterfaceFont, 1, &window),
        sets(Change::InterfaceFont("Avenir".to_owned()))
    );
    assert_eq!(chosen(Setting::InterfaceFont, 3, &window), Outcome::Nothing);

    let change = Change::InterfaceFont("Avenir".to_owned());
    assert_eq!(change.setting(), Setting::InterfaceFont);
    let mut after = config;
    change.put_in(&mut after);
    assert_eq!(after.ui.font_family, "Avenir");
    assert_eq!(after.font.family, "Menlo", "the terminal's own");
    let line = change.line().map(|line| line.to_string());
    assert_eq!(line.as_deref(), Some("[ui] font_family = \"Avenir\""));
    let terminal = Change::Font("Courier".to_owned()).line();
    assert_eq!(
        terminal.map(|written| written.to_string()).as_deref(),
        Some("[font] family = \"Courier\"")
    );
}

#[test]
fn less_and_more_step_through_the_list_and_stop_at_its_ends() {
    let press = |config: &Config, setting, part| pressed(setting, part, config);
    let first = on("Courier", "");
    assert_eq!(press(&first, Setting::Font, Part::Less), Outcome::Nothing);
    assert_eq!(
        press(&first, Setting::Font, Part::More),
        Outcome::Set(Change::Font("Menlo".to_owned()))
    );
    assert_eq!(
        press(&first, Setting::InterfaceFont, Part::Less),
        Outcome::Nothing
    );
    assert_eq!(
        press(&first, Setting::InterfaceFont, Part::More),
        Outcome::Set(Change::InterfaceFont("Avenir".to_owned()))
    );
    let last = on("Menlo", "Menlo");
    assert_eq!(press(&last, Setting::Font, Part::More), Outcome::Nothing);
    assert_eq!(
        press(&last, Setting::InterfaceFont, Part::More),
        Outcome::Nothing
    );
    assert_eq!(
        press(&last, Setting::InterfaceFont, Part::Less),
        Outcome::Set(Change::InterfaceFont("Helvetica".to_owned()))
    );
}

#[test]
fn one_picked_past_the_list_changes_nothing_and_the_log_says_so() {
    let window = has(&on("Menlo", ""));
    let (outcome, lines) = logged(|| chosen(Setting::Font, 9, &window));
    assert_eq!(outcome, Outcome::Nothing);
    assert_eq!(
        at(&lines, Level::Error),
        ["font 9 was picked of a list of 2: nothing is changed"]
    );
}

#[test]
fn a_font_is_not_typed() {
    assert_eq!(
        typed(Setting::Font, "Menlo"),
        Err("Font is not typed".to_owned())
    );
}

// Some monospace fonts are not marked as one: with every font listed the
// terminal's row offers them all, and the interface's is as it was.
#[test]
fn with_every_font_listed_the_terminals_list_is_of_them_all() {
    let mut config = on("Menlo", "");
    config.ui.all_fonts = true;
    assert_eq!(
        said(Setting::Font, &config),
        pairs(&[
            ("Avenir", false),
            ("Courier", false),
            ("Helvetica", false),
            ("Menlo", true)
        ])
    );
    assert_eq!(said(Setting::InterfaceFont, &config).len(), 5);
    assert_eq!(
        chosen(Setting::Font, 0, &has(&config)),
        Outcome::Set(Change::Font("Avenir".to_owned()))
    );
}
