use std::cell::RefCell;
use std::rc::Rc;

use flux_config::rows::{WINDOW_HEIGHT, WINDOW_WIDTH, WINDOW_X, WINDOW_Y};
use flux_config::{Change, Config};
use flux_engine::Saved;
use flux_math::{Point, Size};
use flux_testlog::{at, logged};
use flux_window::WindowFrame;
use log::Level;

use crate::fakes::{FakeSettings, widths};

// As at start, with the file holding the default width, 230.
fn saved() -> (Saved, Rc<RefCell<Vec<Change>>>) {
    let (settings, asked) = FakeSettings::new();
    (
        Saved::new(Some(Box::new(settings)), &Config::default()),
        asked,
    )
}

#[test]
fn a_width_that_is_the_files_is_not_saved() {
    let (mut saved, asked) = saved();
    saved.keep_sidebar_width(230.0);
    assert_eq!(*asked.borrow(), []);
}

#[test]
fn a_new_width_is_saved_once_however_often_it_is_kept() {
    let (mut saved, asked) = saved();
    saved.keep_sidebar_width(300.0);
    saved.keep_sidebar_width(300.0);
    saved.keep_sidebar_width(300.0);
    assert_eq!(*asked.borrow(), widths(&[300.0]));
}

#[test]
fn each_width_it_comes_to_rest_at_is_saved_and_so_is_a_return_to_the_first() {
    let (mut saved, asked) = saved();
    for width in [300.0, 180.0, 180.0, 230.0] {
        saved.keep_sidebar_width(width);
    }
    assert_eq!(*asked.borrow(), widths(&[300.0, 180.0, 230.0]));
}

#[test]
fn with_no_settings_file_the_log_says_the_width_is_not_saved_once() {
    let mut saved = Saved::new(None, &Config::default());
    let ((), said) = logged(|| saved.keep_sidebar_width(300.0));
    assert_eq!(
        at(&said, Level::Info),
        ["[sidebar] width = 300 is not saved: there is no settings file to save it in"]
    );
    let ((), again) = logged(|| saved.keep_sidebar_width(300.0));
    assert_eq!(at(&again, Level::Info), Vec::<&str>::new());
}

// The page asks only for what a press changed, so each line it asks for is
// written, the same value twice too.
#[test]
fn a_line_the_settings_page_asked_for_is_saved_as_it_was_asked() {
    let (mut saved, asked) = saved();
    let size = flux_config::rows::FONT_SIZE;
    for points in [15.0, 16.0, 15.0] {
        saved.keep(size.set_to(points));
    }
    assert_eq!(
        *asked.borrow(),
        [size.set_to(15.0), size.set_to(16.0), size.set_to(15.0)]
    );
    let mut nowhere = Saved::new(None, &Config::default());
    let ((), said) = logged(|| nowhere.keep(size.set_to(15.0)));
    assert_eq!(
        at(&said, Level::Info),
        ["[font] size = 15 is not saved: there is no settings file to save it in"]
    );
}

const fn frame(size: Size, place: Option<Point>) -> WindowFrame {
    WindowFrame { size, place }
}

// As the default file has it, and no place: a Flux that has never quit.
const AT_THE_START: Size = Size::new(1200.0, 800.0);

// Another Flux may have written its own since this one read the file: the
// last to quit is the one the next start opens as.
#[test]
fn a_window_left_as_the_file_had_it_is_saved_all_the_same_and_once() {
    let (mut saved, asked) = saved();
    let left_at = frame(AT_THE_START, Some(Point::new(-1440.0, 25.0)));
    saved.keep_window(Some(left_at));
    let all = [
        WINDOW_WIDTH.set_to(1200),
        WINDOW_HEIGHT.set_to(800),
        WINDOW_X.set_to(-1440.0),
        WINDOW_Y.set_to(25.0),
    ];
    assert_eq!(*asked.borrow(), all);
    saved.keep_window(Some(left_at));
    assert_eq!(*asked.borrow(), all, "once, however often it is kept");
}

// Half a place is none to whoever reads the file: Wayland says no place,
// and none is written.
#[test]
fn a_window_that_says_no_place_saves_its_size_alone() {
    let (settings, asked) = FakeSettings::new();
    let mut config = Config::default();
    config.window.place = Some(Point::new(100.0, 40.0));
    let mut saved = Saved::new(Some(Box::new(settings)), &config);
    saved.keep_window(Some(frame(AT_THE_START, None)));
    assert_eq!(
        *asked.borrow(),
        [WINDOW_WIDTH.set_to(1200), WINDOW_HEIGHT.set_to(800)]
    );
}

#[test]
fn a_size_and_a_place_are_saved_in_whole_points() {
    let (mut saved, asked) = saved();
    saved.keep_window(Some(frame(
        Size::new(1200.4, 640.5),
        Some(Point::new(100.2, -300.6)),
    )));
    assert_eq!(
        *asked.borrow(),
        [
            WINDOW_WIDTH.set_to(1200),
            WINDOW_HEIGHT.set_to(641),
            WINDOW_X.set_to(100.0),
            WINDOW_Y.set_to(-301.0)
        ]
    );
}

// One past its row's range would be refused when the file is next read,
// and the whole place with it.
#[test]
fn a_size_or_a_place_past_what_the_file_takes_is_saved_at_its_end() {
    let (mut saved, asked) = saved();
    saved.keep_window(Some(frame(
        Size::new(120.0, 20_000.0),
        Some(Point::new(-200_000.0, 0.0)),
    )));
    assert_eq!(
        *asked.borrow(),
        [
            WINDOW_WIDTH.set_to(200),
            WINDOW_HEIGHT.set_to(16_000),
            WINDOW_X.set_to(-100_000.0),
            WINDOW_Y.set_to(0.0)
        ]
    );
}

// Its size is the screen's then: the file keeps the last that was the
// window's own.
#[test]
fn a_window_in_full_screen_saves_nothing() {
    let (mut saved, asked) = saved();
    saved.keep_window(None);
    assert_eq!(*asked.borrow(), []);
}

#[test]
fn a_size_or_a_place_that_is_no_number_is_not_saved_and_the_log_says_so() {
    let (mut saved, asked) = saved();
    let no_number = frame(Size::new(900.0, 700.0), Some(Point::new(f32::NAN, 0.0)));
    let ((), said) = logged(|| saved.keep_window(Some(no_number)));
    assert_eq!(*asked.borrow(), [], "none of it");
    let errors = at(&said, Level::Error);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("the window is not saved: it says it is "),
        "{errors:?}"
    );
    saved.keep_window(Some(frame(Size::new(900.0, 700.0), None)));
    assert_eq!(
        *asked.borrow(),
        [WINDOW_WIDTH.set_to(900), WINDOW_HEIGHT.set_to(700)],
        "and what it says next is"
    );
}
