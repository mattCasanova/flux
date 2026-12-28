use std::sync::Arc;

use flux_config::rows::{FONT_FAMILY, FONT_SIZE, SIDEBAR_WIDTH};
use flux_config::{Change, Config, Footer, WriteError};
use flux_engine::{FaceNamed, Live, News, NotSaved, SettingsRead, WindowShape};
use flux_font::{Families, Font};
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::Action;
use flux_math::Point;
use flux_testscene::{HalfItsSize, TERMINAL_FONT, default_theme, named};
use flux_views::TerminalStyle;
use flux_window::App as _;

use crate::drive::{WINDOW, chord_of, every_pane, key_of, noting};
use crate::engine::{LEFT_PRESS, LEFT_RELEASE, Running, SIZE, running, running_on};
use crate::fakes::{Asked, WIDE_FAMILY};
use crate::live::at_the_start;

const APPLIED: &str = "settings applied";

// Every line of words in the frame the engine draws now, with where each
// is.
fn drawn(running: &mut Running) -> Vec<(String, Point)> {
    let _before = running.asked();
    running.engine.draw();
    let mut words = Vec::new();
    for asked in running.asked() {
        if let Asked::Draw { list, .. } = asked {
            words = list
                .texts()
                .map(|text| (text.content.clone(), text.origin))
                .collect();
        }
    }
    words
}

fn says(running: &mut Running, words: &str) -> bool {
    drawn(running).iter().any(|(said, _)| said == words)
}

fn open(running: &mut Running) {
    let chord = chord_of(Action::OpenSettings);
    running.engine.input(Input::Modifiers(chord.modifiers));
    running.engine.input(key_of(chord));
    running.engine.input(Input::Modifiers(Modifiers::default()));
}

// A press on the first words of the page that read so.
fn click_on(running: &mut Running, words: &str) {
    let found = drawn(running).into_iter().find(|(said, _)| said == words);
    let (_, origin) = found.unwrap_or_else(|| panic!("nothing drawn says {words:?}"));
    let at = Point::new(origin.x + 1.0, origin.y + 1.0);
    running.engine.input(Input::PointerMoved(at));
    running.engine.input(LEFT_PRESS);
    running.engine.input(LEFT_RELEASE);
}

fn hears(running: &mut Running, news: News) {
    running.messenger.tell(news);
    running.engine.woken();
}

fn sizes(each: &[f32]) -> Vec<Change> {
    each.iter().map(|size| FONT_SIZE.set_to(*size)).collect()
}

// The settings file read, with this text size in it and the strip as said.
fn read(size: f32, strip: bool) -> News {
    News::Settings(SettingsRead::Taken {
        live: Live {
            terminal: TerminalStyle::new(Font {
                size,
                ..TERMINAL_FONT
            }),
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

#[test]
fn a_press_on_the_page_is_handed_to_the_writer_once_and_a_width_set_there_once() {
    let mut running = running();
    open(&mut running);
    assert_eq!(
        *running.widths_saved.borrow(),
        [],
        "opening it writes nothing"
    );
    click_on(&mut running, "+");
    assert_eq!(*running.widths_saved.borrow(), sizes(&[15.0]));
    running
        .engine
        .input(Input::PointerMoved(Point::new(600.0, 590.0)));
    assert_eq!(*running.widths_saved.borrow(), sizes(&[15.0]), "once");

    click_on(&mut running, "Sidebar");
    click_on(&mut running, "+");
    let width = Config::default().sidebar.width + 10.0;
    assert_eq!(
        *running.widths_saved.borrow(),
        [FONT_SIZE.set_to(15.0), SIDEBAR_WIDTH.set_to(width)],
        "as a width dragged to is, and once"
    );
}

// Each read was made before the last press was written: taking one would
// put the text back to a size the person has left.
#[test]
fn a_read_is_dropped_until_the_last_size_pressed_is_written() {
    let mut running = running();
    open(&mut running);
    click_on(&mut running, "+");
    click_on(&mut running, "+");
    assert_eq!(*running.widths_saved.borrow(), sizes(&[15.0, 16.0]));

    hears(&mut running, read(15.0, false));
    assert!(says(&mut running, "16"), "dropped");
    hears(&mut running, News::Saved(sizes(&[15.0])));
    hears(&mut running, read(15.0, false));
    assert!(says(&mut running, "16"), "16 is on its way yet");

    hears(&mut running, News::Saved(sizes(&[16.0])));
    hears(&mut running, read(16.0, true));
    assert!(says(&mut running, "16"));
    assert!(says(&mut running, APPLIED), "a read is taken again");
    assert_eq!(
        *running.widths_saved.borrow(),
        sizes(&[15.0, 16.0]),
        "what the file says is not written back to it"
    );
}

// The file still says 14, as it did: that is nothing new, so the size
// pressed stands, and the strip the file now asks for is taken.
#[test]
fn a_size_that_could_not_be_saved_stands_when_the_file_is_read_for_another_setting() {
    let mut running = running();
    open(&mut running);
    click_on(&mut running, "+");
    hears(
        &mut running,
        News::NotSaved(NotSaved {
            changes: sizes(&[15.0]),
            cause: WriteError::ReadOnly,
        }),
    );
    assert!(says(
        &mut running,
        "[font] size = 15 is not saved: the file is read-only"
    ));

    hears(&mut running, read(14.0, true));
    assert!(says(&mut running, "15"), "the press stands");
    assert!(says(&mut running, APPLIED), "and the strip is the file's");
}

// The renderer's, which the router never meets: the engine hands it the
// font picked on the page in the turn it was picked, and the shell learns its
// size in the new cell when its tab is next in front.
#[test]
fn a_font_picked_on_the_page_is_the_renderers_and_the_shells_follow() {
    let window = WindowShape {
        size: SIZE,
        ..WINDOW
    };
    let (router, shells) = noting(window, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    let mut running = running_on(router);
    let columns = || shells.told_last(pane).map(|size| size.grid.columns);
    assert_eq!(columns(), Some(96));

    let installed = Families {
        every: vec!["Menlo".to_owned(), WIDE_FAMILY.to_owned()],
        monospace: vec!["Menlo".to_owned(), WIDE_FAMILY.to_owned()],
    };
    hears(&mut running, News::Fonts(Arc::new(installed)));
    open(&mut running);
    // To the font's row, its list opened, and the one after the one in use.
    for key in [
        NamedKey::ArrowDown,
        NamedKey::ArrowDown,
        NamedKey::Enter,
        NamedKey::ArrowDown,
    ] {
        running.engine.input(Input::Key(named(key)));
    }
    let _before = running.asked();
    running.engine.input(Input::Key(named(NamedKey::Enter)));
    let families: Vec<String> = running
        .asked()
        .into_iter()
        .filter_map(|asked| match asked {
            Asked::SetTerminalFace(family) => Some(family),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetScale(_)
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_)
            | Asked::Draw { .. } => None,
        })
        .collect();
    assert_eq!(families, [WIDE_FAMILY]);
    assert_eq!(
        *running.widths_saved.borrow(),
        [FONT_FAMILY.set_to(WIDE_FAMILY)]
    );
    assert!(says(&mut running, WIDE_FAMILY), "the row says it");

    // A cell of 8.5 points: 90 in 770.
    running.engine.input(Input::Key(named(NamedKey::Escape)));
    assert_eq!(columns(), Some(90));
}
