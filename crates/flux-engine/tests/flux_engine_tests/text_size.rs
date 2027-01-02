use flux_config::Config;
use flux_engine::{FaceNamed, Live, News, Router, SettingsRead};
use flux_font::Font;
use flux_keys::Action;
use flux_testscene::{HalfItsSize, TERMINAL_FONT, default_theme};
use flux_views::TerminalStyle;

use crate::drive::{Drive as _, at_any_moment, chord_of, flux, press, said};
use crate::live::at_the_start;

// The settings file read, saying the terminal's text is so many points.
fn the_file_says(size: f32) -> News {
    News::Settings(SettingsRead::Taken {
        live: Live {
            terminal: TerminalStyle::new(Font {
                size,
                ..TERMINAL_FONT
            }),
            ..at_the_start()
        },
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    })
}

fn hears(router: &mut Router, news: News) -> bool {
    router.hear(news, at_any_moment(&HalfItsSize))
}

// The size every pane's rows are drawn at.
fn drawn_at(router: &Router) -> f32 {
    let list = router.drawn();
    let sizes: Vec<f32> = list.cell_grids().map(|grid| grid.size).collect();
    let first = *sizes
        .first()
        .unwrap_or_else(|| panic!("no pane draws its rows"));
    assert!(
        sizes.iter().all(|size| (size - first).abs() < f32::EPSILON),
        "{sizes:?}"
    );
    first
}

fn is(router: &Router, size: f32) -> bool {
    (drawn_at(router) - size).abs() < f32::EPSILON
}

// The made-up terminal font is 14 points, as the settings file's own is.
#[test]
fn the_keys_move_the_text_a_point_and_the_third_puts_it_back() {
    let mut router = flux();
    assert!(is(&router, 14.0));
    assert!(press(&mut router, chord_of(Action::FontBigger)));
    assert!(press(&mut router, chord_of(Action::FontBigger)));
    assert!(is(&router, 16.0));
    assert!(press(&mut router, chord_of(Action::FontSmaller)));
    assert!(is(&router, 15.0));
    assert!(press(&mut router, chord_of(Action::FontReset)));
    assert!(is(&router, 14.0));
}

// The old Flux's rule: a key is for this run, and the file stays as the
// person set it.
#[test]
fn a_key_writes_no_line_of_the_settings_file() {
    let mut router = flux();
    for action in [
        Action::FontBigger,
        Action::FontSmaller,
        Action::FontSmaller,
        Action::FontReset,
    ] {
        router.act(action);
        assert_eq!(router.asked_to_save(), [], "{action:?}");
    }
}

#[test]
fn the_text_stops_at_the_least_and_the_most_the_settings_file_may_say() {
    let mut router = flux();
    assert!(hears(&mut router, the_file_says(199.5)));
    router.act(Action::FontBigger);
    assert!(is(&router, 200.0));
    router.act(Action::FontBigger);
    assert!(is(&router, 200.0));
    assert!(hears(&mut router, the_file_says(4.5)));
    router.act(Action::FontSmaller);
    assert!(is(&router, 4.0));
    router.act(Action::FontSmaller);
    assert!(is(&router, 4.0));
}

#[test]
fn it_goes_back_to_the_size_the_settings_file_says_now() {
    let mut router = flux();
    assert!(hears(&mut router, the_file_says(20.0)));
    router.act(Action::FontBigger);
    router.act(Action::FontBigger);
    assert!(is(&router, 22.0));
    router.act(Action::FontReset);
    assert!(is(&router, 20.0));
}

// A file saved for another setting says the size it said before: the
// window keeps what the keys came to.
#[test]
fn a_size_from_the_keys_stands_until_the_file_says_another() {
    let mut router = flux();
    router.act(Action::FontBigger);
    let _nothing_new = hears(&mut router, the_file_says(14.0));
    assert!(is(&router, 15.0));
    assert!(hears(&mut router, the_file_says(18.0)));
    assert!(is(&router, 18.0));
}

#[test]
fn the_settings_page_shows_the_size_the_keys_came_to() {
    let mut router = flux();
    router.act(Action::FontBigger);
    router.act(Action::OpenSettings);
    let shown = said(&router);
    assert!(shown.iter().any(|words| words == "Text size"), "{shown:?}");
    assert!(shown.iter().any(|words| words == "15"), "{shown:?}");
}
