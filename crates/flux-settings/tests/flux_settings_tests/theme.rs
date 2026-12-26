use flux_config::Config;
use flux_settings::{Change, Choice, Control, Outcome, Part, Setting, choices, chosen, typed};
use flux_testlog::{at, logged};
use log::Level;

use crate::{has, pressed, rows};

// The three there are to pick from are Flux's own, "nord" and "dracula",
// in that order.
fn on(name: Option<&str>) -> Config {
    let mut config = Config::default();
    config.theme.name = name.map(str::to_owned);
    config
}

fn shown(config: &Config) -> Control {
    let section = rows(1, config);
    let row = section.iter().find(|row| row.setting == Setting::Theme);
    row.map_or_else(|| panic!("no row of the theme"), |row| row.control.clone())
}

fn says(title: &str) -> Control {
    Control::Choice(title.to_owned())
}

fn sets(name: &str) -> Outcome {
    Outcome::Set(Change::Theme(name.to_owned()))
}

#[test]
fn the_themes_row_says_the_title_of_the_one_in_use() {
    assert_eq!(shown(&on(None)), says("Tokyo Night Storm"), "Flux's own");
    assert_eq!(shown(&on(Some("nord"))), says("Nord"));
    assert_eq!(shown(&on(Some("Nord"))), says("Nord"), "as a theme loads");
    assert_eq!(
        shown(&on(Some("paper"))),
        says("paper"),
        "one in no list, by the name the file has"
    );
}

#[test]
fn a_press_on_the_themes_control_opens_its_list_with_the_one_in_use_marked() {
    let config = on(Some("nord"));
    assert_eq!(
        pressed(Setting::Theme, Part::Control, &config),
        Outcome::Choose
    );
    assert_eq!(
        pressed(Setting::Theme, Part::Body, &config),
        Outcome::Nothing
    );
    let offered = choices(Setting::Theme, &has(&config));
    let choice = |says: &str, is_current| Choice {
        says: says.to_owned(),
        is_current,
    };
    assert_eq!(
        offered,
        [
            choice("Tokyo Night Storm", false),
            choice("Nord", true),
            choice("Dracula", false)
        ]
    );
    assert_eq!(choices(Setting::Bold, &has(&config)), [], "it has no list");
}

#[test]
fn a_theme_picked_is_set_by_its_files_name_and_the_one_in_use_is_no_change() {
    let config = on(Some("nord"));
    assert_eq!(chosen(Setting::Theme, 2, &has(&config)), sets("dracula"));
    assert_eq!(chosen(Setting::Theme, 1, &has(&config)), Outcome::Nothing);

    let change = Change::Theme("dracula".to_owned());
    assert_eq!(change.setting(), Setting::Theme);
    assert_eq!(
        change
            .line()
            .map_or_else(String::new, |line| line.to_string()),
        "[theme] name = \"dracula\""
    );
    let mut after = config;
    change.put_in(&mut after);
    assert_eq!(shown(&after), says("Dracula"));
}

#[test]
fn the_keys_step_through_the_themes_and_stop_at_both_ends() {
    let (first, last) = (on(None), on(Some("dracula")));
    assert_eq!(pressed(Setting::Theme, Part::More, &first), sets("nord"));
    assert_eq!(
        pressed(Setting::Theme, Part::Less, &first),
        Outcome::Nothing
    );
    assert_eq!(pressed(Setting::Theme, Part::Less, &last), sets("nord"));
    assert_eq!(pressed(Setting::Theme, Part::More, &last), Outcome::Nothing);
    let in_no_list = on(Some("paper"));
    for part in [Part::Less, Part::More] {
        assert_eq!(
            pressed(Setting::Theme, part, &in_no_list),
            sets("tokyo-night-storm"),
            "the first of them"
        );
    }
}

#[test]
fn a_pick_past_the_list_or_of_a_row_with_none_changes_nothing_and_is_logged() {
    let window = has(&on(None));
    let (outcome, said) = logged(|| chosen(Setting::Theme, 3, &window));
    assert_eq!(outcome, Outcome::Nothing);
    assert_eq!(
        at(&said, Level::Error),
        ["theme 3 was picked of a list of 3: nothing is changed"]
    );
    let (of_no_list, said_of_it) = logged(|| chosen(Setting::Bold, 0, &window));
    assert_eq!(of_no_list, Outcome::Nothing);
    assert_eq!(
        at(&said_of_it, Level::Error),
        ["Bold has no list to pick from: nothing is changed"]
    );
}

#[test]
fn the_theme_is_not_typed() {
    assert_eq!(
        typed(Setting::Theme, "nord"),
        Err("Theme is not typed".to_owned())
    );
}
