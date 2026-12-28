// The list of themes that lies over the window: the old Flux's, where each
// theme is seen in the window as its row is chosen.

use flux_config::Config;
use flux_config::rows::THEME_NAME;
use flux_engine::{News, Router};
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::Action;
use flux_testscene::{HalfItsSize, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, WINDOW, chord_of, click, every_pane, noting, press,
};
use crate::themes::{asked, click_on, colors, hears, keys, listed, says};

const STORM: &str = "tokyo-night-storm";
const ITS_TITLE: &str = "CHANGE THEME";

// Flux on its own theme, told of three to pick from.
fn with_three() -> Router {
    let (mut router, _shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let three = [STORM, "nord", "dracula"].map(listed);
    let _nothing_drawn = hears(&mut router, News::Themes(three.into()));
    router
}

fn open(router: &mut Router) {
    assert!(press(router, chord_of(Action::PickTheme)));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
}

fn open_with_three() -> Router {
    let mut router = with_three();
    open(&mut router);
    router
}

fn type_in(router: &mut Router, text: &str) {
    for letter in text.chars() {
        assert!(router.given(Input::Key(typed(&letter.to_string()))));
    }
}

fn is_open(router: &Router) -> bool {
    says(router, "Dracula")
}

#[test]
fn its_keys_open_it_on_the_theme_in_use_and_the_window_is_as_it_was() {
    let mut router = with_three();
    assert!(!is_open(&router));
    open(&mut router);
    for words in [ITS_TITLE, "Tokyo Night Storm", "Nord", "Dracula", "in use"] {
        assert!(says(&router, words), "{words}");
    }
    assert_eq!(*router.theme(), colors(STORM));
    assert_eq!(asked(&mut router), []);

    open(&mut router);
    assert!(!is_open(&router), "and close it again");
}

#[test]
fn the_window_is_in_the_colors_of_the_row_moved_to_and_no_line_is_asked_of_the_file() {
    let mut router = open_with_three();
    keys(&mut router, &[NamedKey::ArrowDown]);
    assert_eq!(*router.theme(), colors("nord"));
    keys(&mut router, &[NamedKey::ArrowDown]);
    assert_eq!(*router.theme(), colors("dracula"));
    assert_eq!(asked(&mut router), []);
}

#[test]
fn escape_closes_it_and_the_window_has_its_own_colors_again() {
    let mut router = open_with_three();
    keys(&mut router, &[NamedKey::ArrowDown, NamedKey::Escape]);
    assert!(!is_open(&router));
    assert_eq!(*router.theme(), colors(STORM));
    assert_eq!(asked(&mut router), []);
}

#[test]
fn enter_keeps_the_theme_shown_and_asks_its_line_of_the_file() {
    let mut router = open_with_three();
    keys(
        &mut router,
        &[NamedKey::ArrowDown, NamedKey::ArrowDown, NamedKey::Enter],
    );
    assert!(!is_open(&router));
    assert_eq!(*router.theme(), colors("dracula"));
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("dracula")]);

    // It opens on the one kept, the last: the one over it is the second.
    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowUp]);
    assert_eq!(*router.theme(), colors("nord"));
}

#[test]
fn enter_on_the_theme_in_use_closes_it_and_asks_nothing() {
    let mut router = open_with_three();
    keys(&mut router, &[NamedKey::Enter]);
    assert!(!is_open(&router));
    assert_eq!(*router.theme(), colors(STORM));
    assert_eq!(asked(&mut router), []);
}

#[test]
fn what_is_typed_finds_themes_by_either_name_and_the_first_found_is_shown() {
    let mut router = open_with_three();
    type_in(&mut router, "drac");
    assert!(says(&router, "Dracula") && !says(&router, "Nord"));
    assert_eq!(*router.theme(), colors("dracula"));

    // As the settings file names it, not as it is shown.
    keys(&mut router, &[NamedKey::Backspace; 4]);
    type_in(&mut router, "t-n");
    assert!(says(&router, "Tokyo Night Storm") && !says(&router, "Nord"));
    assert_eq!(*router.theme(), colors(STORM));

    type_in(&mut router, "zzz");
    assert!(says(&router, "CHANGE THEME \u{b7} nothing matches"));
    assert_eq!(*router.theme(), colors(STORM), "none found: its own");
    keys(&mut router, &[NamedKey::Enter]);
    assert_eq!(asked(&mut router), [], "and Enter keeps none");
}

#[test]
fn a_press_on_a_row_keeps_its_theme() {
    let mut router = open_with_three();
    click_on(&mut router, "Nord");
    assert!(!is_open(&router));
    assert_eq!(*router.theme(), colors("nord"));
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("nord")]);
}

#[test]
fn a_press_off_it_and_another_actions_keys_close_it_and_keep_nothing() {
    let mut router = open_with_three();
    keys(&mut router, &[NamedKey::ArrowDown]);
    assert!(click(&mut router, IN_THE_MAIN_AREA));
    assert!(!is_open(&router));
    assert_eq!(*router.theme(), colors(STORM));

    open(&mut router);
    keys(&mut router, &[NamedKey::ArrowDown]);
    assert!(press(&mut router, chord_of(Action::SplitRight)));
    assert!(!is_open(&router));
    assert_eq!(every_pane(&router).len(), 2, "and the action is run");
    assert_eq!(*router.theme(), colors(STORM));
    assert_eq!(asked(&mut router), []);
}

#[test]
fn the_themes_folder_changing_under_it_keeps_the_row_chosen_where_its_theme_is_there() {
    let mut router = open_with_three();
    keys(&mut router, &[NamedKey::ArrowDown, NamedKey::ArrowDown]);
    let two = [STORM, "dracula"].map(listed);
    assert!(hears(&mut router, News::Themes(two.into())));
    assert!(is_open(&router) && !says(&router, "Nord"));
    assert_eq!(*router.theme(), colors("dracula"));

    let one = [STORM].map(listed);
    assert!(hears(&mut router, News::Themes(one.into())));
    assert!(says(&router, ITS_TITLE) && !is_open(&router));
    assert_eq!(*router.theme(), colors(STORM));
}

#[test]
fn the_palette_opens_it_by_its_name() {
    let mut router = with_three();
    assert!(press(&mut router, chord_of(Action::CommandPalette)));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    type_in(&mut router, "change theme");
    keys(&mut router, &[NamedKey::Enter]);
    assert!(says(&router, ITS_TITLE) && is_open(&router));
}

#[test]
fn the_pointer_on_a_theme_s_row_shows_it_in_the_window_as_a_key_does() {
    let mut router = open_with_three();
    let list = router.drawn();
    let row = list.texts().find(|text| text.content == "Dracula");
    let at = row.map(|text| text.origin).expect("its row");
    let on_it = flux_math::Point::new(at.x + 4.0, at.y + 4.0);
    assert!(router.given(Input::PointerMoved(on_it)));
    assert_eq!(*router.theme(), colors("dracula"));
    keys(&mut router, &[NamedKey::ArrowUp]);
    assert_eq!(*router.theme(), colors("nord"), "the keys go on from it");
    assert_eq!(asked(&mut router), [], "and nothing is asked of the file");
}
