use flux_config::{Config, Footer, Sidebar, WriteError};
use flux_engine::{FaceNamed, Live, News, NotSaved, SettingsRead};
use flux_input::Input;
use flux_math::Point;
use flux_testscene::default_theme;
use flux_window::App as _;

use crate::engine::{LEFT_PRESS, LEFT_RELEASE, Running, running};
use crate::fakes::{Asked, widths};
use crate::live::at_the_start;

// What is drawn now: its words, and how wide the sidebar's panel is.
fn drawn(running: &mut Running) -> (Vec<String>, f32) {
    let _before = running.asked();
    running.engine.draw();
    let panel = default_theme().ui.tab_bg;
    let mut seen = (Vec::new(), 0.0);
    for asked in running.asked() {
        if let Asked::Draw { list, .. } = asked {
            seen.0 = list.texts().map(|text| text.content.clone()).collect();
            seen.1 = list
                .rects()
                .find(|&(_, color)| color == panel)
                .map_or(0.0, |(rect, _)| rect.size.width);
        }
    }
    seen
}

fn panel(running: &mut Running) -> f32 {
    drawn(running).1
}

// The sidebar's edge, taken where a panel of `from` has it and let go at
// `to`.
fn drag(running: &mut Running, from: f32, to: f32) {
    running
        .engine
        .input(Input::PointerMoved(Point::new(from + 1.0, 300.0)));
    running.engine.input(LEFT_PRESS);
    running
        .engine
        .input(Input::PointerMoved(Point::new(to, 300.0)));
    running.engine.input(LEFT_RELEASE);
}

// The settings file read, with this width in it and the strip as said.
fn read(width: f32, strip: bool) -> News {
    News::Settings(SettingsRead::Taken {
        live: Live {
            sidebar: Sidebar {
                width,
                ..Config::default().sidebar
            },
            footer: Footer {
                show: strip,
                muted: false,
            },
            ..at_the_start()
        },
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    })
}

fn hears(running: &mut Running, news: News) {
    running.messenger.tell(news);
    running.engine.woken();
}

fn is(width: f32, wanted: f32) -> bool {
    (width - wanted).abs() < f32::EPSILON
}

// The read was made before the write, or between two: taking it would put
// the sidebar back where it was dragged from.
#[test]
fn a_read_that_comes_while_a_write_is_on_its_way_is_dropped_and_the_next_is_taken() {
    let mut running = running();
    drag(&mut running, 230.0, 300.0);
    assert_eq!(*running.widths_saved.borrow(), widths(&[300.0]));

    hears(&mut running, read(250.0, false));
    assert!(is(panel(&mut running), 300.0), "dropped");

    hears(&mut running, News::Saved(widths(&[300.0])));
    hears(&mut running, read(250.0, false));
    assert!(is(panel(&mut running), 250.0), "taken");
    assert_eq!(
        *running.widths_saved.borrow(),
        widths(&[300.0]),
        "the file's own width is not written back to it"
    );
}

// The writer told of the first width after the second was asked for.
#[test]
fn word_of_an_older_write_leaves_the_newer_one_on_its_way() {
    let mut running = running();
    drag(&mut running, 230.0, 300.0);
    drag(&mut running, 300.0, 350.0);
    assert_eq!(*running.widths_saved.borrow(), widths(&[300.0, 350.0]));

    hears(&mut running, News::Saved(widths(&[300.0])));
    hears(&mut running, read(300.0, false));
    assert!(is(panel(&mut running), 350.0), "350 is on its way yet");

    hears(&mut running, News::Saved(widths(&[350.0])));
    hears(&mut running, read(350.0, true));
    assert!(is(panel(&mut running), 350.0));
    assert!(
        drawn(&mut running)
            .0
            .contains(&"settings applied".to_owned()),
        "a read is taken again: the strip is the file's"
    );
}

// The file still says 230, as it did: that is nothing new, and the width
// the window has stands. It is asked for again, as it differs.
#[test]
fn a_width_that_could_not_be_saved_stands_when_the_file_is_read_for_another_setting() {
    let mut running = running();
    drag(&mut running, 230.0, 300.0);
    hears(
        &mut running,
        News::NotSaved(NotSaved {
            changes: widths(&[300.0]),
            cause: WriteError::ReadOnly,
        }),
    );

    hears(&mut running, read(230.0, true));
    let (words, panel) = drawn(&mut running);
    assert!(is(panel, 300.0), "{panel}");
    assert!(words.contains(&"settings applied".to_owned()), "{words:?}");
    assert_eq!(*running.widths_saved.borrow(), widths(&[300.0, 300.0]));
}
