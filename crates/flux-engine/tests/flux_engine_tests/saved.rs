use std::cell::RefCell;
use std::rc::Rc;

use flux_config::{Change, Config};
use flux_engine::Saved;
use flux_testlog::{at, logged};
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
