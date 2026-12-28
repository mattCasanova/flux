use flux_config::{Config, FontWeight, UiWeight};
use flux_settings::{Change, Choice, Control, Outcome, Part, Setting, choices, chosen, typed};
use flux_testlog::{at, logged};
use log::Level;

use crate::{has, pressed, rows};

fn on(weight: UiWeight) -> Config {
    let mut config = Config::default();
    config.ui.font_weight = weight;
    config
}

fn shown(config: &Config) -> Control {
    let section = rows(5, config);
    let row = section
        .iter()
        .find(|row| row.setting == Setting::InterfaceWeight);
    row.map_or_else(|| panic!("no row of the weight"), |row| row.control.clone())
}

fn sets(weight: UiWeight) -> Outcome {
    Outcome::Set(Change::InterfaceWeight(weight))
}

#[test]
fn the_weights_row_says_the_one_the_window_has() {
    for (weight, says) in [
        (UiWeight::Normal, "Normal"),
        (UiWeight::Semibold, "Semibold"),
        (UiWeight::Bold, "Bold"),
    ] {
        assert_eq!(shown(&on(weight)), Control::Choice(says.to_owned()));
    }
}

#[test]
fn a_press_on_the_weights_control_opens_its_list_of_three_lightest_first() {
    let config = on(UiWeight::Semibold);
    assert_eq!(
        pressed(Setting::InterfaceWeight, Part::Control, &config),
        Outcome::Choose
    );
    assert_eq!(
        pressed(Setting::InterfaceWeight, Part::Body, &config),
        Outcome::Nothing
    );
    let choice = |says: &str, is_current| Choice {
        says: says.to_owned(),
        is_current,
    };
    assert_eq!(
        choices(Setting::InterfaceWeight, &has(&config)),
        [
            choice("Normal", false),
            choice("Semibold", true),
            choice("Bold", false)
        ]
    );
}

#[test]
fn one_picked_is_set_in_the_window_and_the_file_and_the_one_in_use_is_nothing() {
    let config = on(UiWeight::Normal);
    let window = has(&config);
    assert_eq!(
        chosen(Setting::InterfaceWeight, 0, &window),
        Outcome::Nothing
    );
    assert_eq!(
        chosen(Setting::InterfaceWeight, 1, &window),
        sets(UiWeight::Semibold)
    );
    assert_eq!(
        chosen(Setting::InterfaceWeight, 2, &window),
        sets(UiWeight::Bold)
    );

    let change = Change::InterfaceWeight(UiWeight::Semibold);
    assert_eq!(change.setting(), Setting::InterfaceWeight);
    assert!(!change.is_had(&window));
    let mut after = config;
    change.put_in(&mut after);
    assert_eq!(after.ui.font_weight, UiWeight::Semibold);
    assert_eq!(after.font.weight, FontWeight::Normal, "the terminal's own");
    assert!(change.is_had(&has(&after)));
    let line = change.line().map(|line| line.to_string());
    assert_eq!(line.as_deref(), Some("[ui] font_weight = \"semibold\""));
}

#[test]
fn less_is_the_next_lighter_and_more_the_next_heavier_and_neither_past_an_end() {
    let press = |weight, part| pressed(Setting::InterfaceWeight, part, &on(weight));
    assert_eq!(press(UiWeight::Normal, Part::Less), Outcome::Nothing);
    assert_eq!(
        press(UiWeight::Normal, Part::More),
        sets(UiWeight::Semibold)
    );
    assert_eq!(
        press(UiWeight::Semibold, Part::Less),
        sets(UiWeight::Normal)
    );
    assert_eq!(press(UiWeight::Semibold, Part::More), sets(UiWeight::Bold));
    assert_eq!(press(UiWeight::Bold, Part::Less), sets(UiWeight::Semibold));
    assert_eq!(press(UiWeight::Bold, Part::More), Outcome::Nothing);
}

#[test]
fn one_picked_past_the_list_changes_nothing_and_the_log_says_so() {
    let window = has(&on(UiWeight::Normal));
    let (outcome, said) = logged(|| chosen(Setting::InterfaceWeight, 3, &window));
    assert_eq!(outcome, Outcome::Nothing);
    assert_eq!(
        at(&said, Level::Error),
        ["weight 3 was picked of a list of 3: nothing is changed"]
    );
}

#[test]
fn the_weight_is_not_typed() {
    assert_eq!(
        typed(Setting::InterfaceWeight, "bold"),
        Err("Interface text weight is not typed".to_owned())
    );
}
