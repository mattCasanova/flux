use flux_config::rows::THEME_NAME;
use flux_config::{Change, Config};
use flux_engine::{FaceNamed, News, Router, SettingsRead};
use flux_input::{Input, Modifiers, NamedKey, Wheel};
use flux_keys::Action;
use flux_math::Point;
use flux_testscene::{HalfItsSize, named};
use flux_theme::{Theme, ThemeListed, Themes};

use crate::drive::{Drive as _, WINDOW, at_any_moment, chord_of, click, noting, press, said};
use crate::live::at_the_start;

pub(crate) fn listed(name: &str) -> ThemeListed {
    let loaded = Themes::built_in().load(name);
    let loaded = loaded.unwrap_or_else(|error| panic!("{name}: {error}"));
    ThemeListed {
        name: name.to_owned(),
        title: loaded.title,
        theme: loaded.theme,
    }
}

pub(crate) fn colors(name: &str) -> Theme {
    listed(name).theme
}

pub(crate) fn hears(router: &mut Router, news: News) -> bool {
    router.hear(news, at_any_moment(&HalfItsSize))
}

// The settings file read: it names this theme, in these colors, and says
// nothing else new.
fn read(named: Option<&str>, theme: Theme) -> News {
    News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(theme),
        theme_named: named.map(str::to_owned),
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    })
}

// Flux on its own theme, told of three to pick from, with the settings
// page open at the theme's section and the keys on the theme's row.
fn on_the_themes_row() -> Router {
    let (mut router, _shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let three = ["tokyo-night-storm", "nord", "dracula"].map(listed);
    let _nothing_drawn = hears(&mut router, News::Themes(three.into()));
    let _drawn = press(&mut router, chord_of(Action::OpenSettings));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    keys(&mut router, &[NamedKey::Tab, NamedKey::ArrowDown]);
    router
}

pub(crate) fn keys(router: &mut Router, each: &[NamedKey]) {
    for one in each {
        let _drawn = router.given(Input::Key(named(*one)));
    }
}

pub(crate) fn says(router: &Router, words: &str) -> bool {
    said(router).iter().any(|text| text == words)
}

fn on(router: &Router, words: &str) -> Point {
    let list = router.drawn();
    let found = list.texts().find(|text| text.content == words);
    let origin = found.map_or_else(
        || panic!("nothing drawn says {words:?}"),
        |text| text.origin,
    );
    Point::new(origin.x + 1.0, origin.y + 1.0)
}

pub(crate) fn click_on(router: &mut Router, words: &str) {
    let at = on(router, words);
    let _drawn = click(router, at);
}

pub(crate) fn asked(router: &mut Router) -> Vec<Change> {
    router.asked_to_save()
}

fn is_open(router: &Router) -> bool {
    says(router, "Dracula")
}

#[test]
fn a_theme_picked_from_the_rows_list_is_on_the_window_at_once_and_asked_of_the_file() {
    let mut router = on_the_themes_row();
    assert!(says(&router, "Tokyo Night Storm") && !is_open(&router));
    keys(&mut router, &[NamedKey::Enter]);
    assert!(is_open(&router), "Enter on the row opens its list");
    assert_eq!(asked(&mut router), [], "which changes nothing yet");

    keys(&mut router, &[NamedKey::ArrowDown, NamedKey::Enter]);
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("nord")]);
    assert_eq!(*router.theme(), colors("nord"));
    assert!(says(&router, "Nord") && !is_open(&router), "and closes");

    // The row's keys step through them with no list, and stop at the ends.
    keys(&mut router, &[NamedKey::ArrowRight, NamedKey::ArrowRight]);
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("dracula")]);
    assert_eq!(*router.theme(), colors("dracula"));
    keys(&mut router, &[NamedKey::ArrowLeft]);
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("nord")]);
}

#[test]
fn a_press_opens_the_list_and_one_on_a_row_of_it_picks_that_theme() {
    let mut router = on_the_themes_row();
    click_on(&mut router, "Tokyo Night Storm");
    assert!(is_open(&router));
    click_on(&mut router, "Dracula");
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("dracula")]);
    assert_eq!(*router.theme(), colors("dracula"));
    assert!(!says(&router, "Nord"), "closed, and the row says Dracula");
}

#[test]
fn the_list_closes_with_nothing_picked_at_escape_and_at_a_press_off_it() {
    let mut router = on_the_themes_row();
    let storm = colors("tokyo-night-storm");

    keys(&mut router, &[NamedKey::Enter, NamedKey::ArrowDown]);
    keys(&mut router, &[NamedKey::Escape]);
    assert!(!is_open(&router), "Escape closes it");
    assert_eq!(router.tabs().current(), 1, "and does not leave the page");

    // The control it hangs from closes it, and does not open it again.
    click_on(&mut router, "Tokyo Night Storm");
    assert!(is_open(&router));
    let on_the_control = on(&router, "Theme");
    let on_the_box = Point::new(on(&router, "Nord").x, on_the_control.y + 8.0);
    let _drawn = click(&mut router, on_the_box);
    assert!(!is_open(&router), "a press on its control");

    click_on(&mut router, "Tokyo Night Storm");
    click_on(&mut router, "Appearance");
    assert!(!is_open(&router) && says(&router, "Text size"));

    keys(
        &mut router,
        &[NamedKey::Tab, NamedKey::ArrowDown, NamedKey::Enter],
    );
    assert!(is_open(&router));
    click_on(&mut router, "Search tabs...");
    assert!(!is_open(&router), "a press off the page");

    assert_eq!(asked(&mut router), []);
    assert_eq!(*router.theme(), storm);
}

#[test]
fn the_wheel_over_the_list_is_the_lists_and_moves_no_row_of_the_page() {
    let mut router = on_the_themes_row();
    keys(&mut router, &[NamedKey::Enter]);
    let over = on(&router, "Nord");
    let _moved = router.given(Input::PointerMoved(over));
    let _turned = router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: -1.0 }));
    assert!(is_open(&router) && says(&router, "Theme"));
}

#[test]
fn with_no_theme_listed_yet_the_row_says_there_is_nothing_to_pick_from() {
    let (mut router, _shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let _drawn = press(&mut router, chord_of(Action::OpenSettings));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    keys(
        &mut router,
        &[NamedKey::Tab, NamedKey::ArrowDown, NamedKey::Enter],
    );
    assert!(
        says(&router, "Theme: there is nothing to pick from yet"),
        "{:?}",
        said(&router)
    );
    // The row names Flux's own by the name the file would.
    assert!(says(&router, "tokyo-night-storm"));
}

#[test]
fn a_theme_the_file_comes_to_name_is_the_windows_and_the_row_says_it() {
    let mut router = on_the_themes_row();
    assert!(hears(&mut router, read(Some("nord"), colors("nord"))));
    assert_eq!(*router.theme(), colors("nord"));
    assert!(says(&router, "Nord"));

    // The file's own theme, in other colors: its file was changed.
    assert!(hears(&mut router, read(Some("nord"), colors("dracula"))));
    assert_eq!(*router.theme(), colors("dracula"));
    assert!(says(&router, "Nord"), "it is named as it was");
}

// A read of the file that does not yet name the theme picked: made before
// the write, or after a write that failed.
#[test]
fn a_theme_picked_and_not_yet_in_the_file_is_kept_at_a_read_of_the_file() {
    let mut router = on_the_themes_row();
    keys(&mut router, &[NamedKey::ArrowRight]);
    assert_eq!(asked(&mut router), [THEME_NAME.set_to("nord")]);

    let _nothing_new = hears(&mut router, read(None, colors("tokyo-night-storm")));
    assert_eq!(*router.theme(), colors("nord"));
    assert!(says(&router, "Nord"));

    // Once the file names it, the window is on the file's colors of it.
    let _taken = hears(&mut router, read(Some("nord"), colors("nord")));
    assert_eq!(*router.theme(), colors("nord"));
    // And a theme the file comes to name then is taken over the pick.
    keys(&mut router, &[NamedKey::ArrowRight]);
    assert_eq!(*router.theme(), colors("dracula"));
    let _the_files = hears(&mut router, read(None, colors("tokyo-night-storm")));
    assert_eq!(*router.theme(), colors("tokyo-night-storm"));
    assert!(says(&router, "Tokyo Night Storm"));
}

#[test]
fn themes_told_of_while_the_list_is_open_are_in_it() {
    let mut router = on_the_themes_row();
    keys(&mut router, &[NamedKey::Enter]);
    assert!(!says(&router, "Kanagawa"));
    let four = ["tokyo-night-storm", "nord", "dracula", "kanagawa"].map(listed);
    let _nothing_drawn = hears(&mut router, News::Themes(four.into()));
    // The page is told at the keep any input ends in.
    let _moved = router.given(Input::PointerMoved(Point::new(5.0, 5.0)));
    assert!(is_open(&router) && says(&router, "Kanagawa"));
}
