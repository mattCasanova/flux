use std::time::Duration;

use flux_config::{Change, Config, NewValue, WriteError};
use flux_engine::WindowShape;
use flux_engine::{FaceNamed, News, NotSaved, SettingsRead};
use flux_input::Input;
use flux_math::{PixelSize, Scale};
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::{HalfItsSize, default_theme};
use flux_window::App as _;
use log::Level;

use crate::drive::{WINDOW, every_pane, noting};
use crate::engine::{Running, SIZE, running, running_on};
use crate::fakes::{Asked, WIDE_FAMILY, widths};
use crate::live::at_the_start;

const WIDTH_NOT_SAVED: &str = "[sidebar] width = 300 is not saved: the file is read-only";
const THEME_NOT_SAVED: &str = "[theme] name = \"nord\" is not saved: there is no file to change";

// What the thread that writes the settings file tells of a write
// it could not make.
fn not_saved(changes: Vec<Change>, cause: WriteError) -> News {
    News::NotSaved(NotSaved { changes, cause })
}

fn width_not_saved() -> News {
    not_saved(widths(&[300.0]), WriteError::ReadOnly)
}

fn theme_named(name: &str) -> Vec<Change> {
    vec![Change {
        table: Some("theme"),
        key: "name",
        to: NewValue::Text(name.to_owned()),
    }]
}

// Every line of words in the frame the engine draws now.
fn said(running: &mut Running) -> Vec<String> {
    let _before = running.asked();
    running.engine.draw();
    running
        .asked()
        .iter()
        .flat_map(|asked| match asked {
            Asked::Draw { list, .. } => list.texts().map(|text| text.content.clone()).collect(),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_)
            | Asked::SetScale(_)
            | Asked::SetTerminalFace(_) => Vec::new(),
        })
        .collect()
}

#[test]
fn a_setting_not_saved_is_said_on_screen_once_the_engine_is_woken() {
    let mut running = running();
    running.messenger.tell(width_not_saved());
    assert_eq!(running.wakes_asked(), 1, "the loop is asked to wake");
    assert_eq!(running.window.redraws_asked.get(), 1, "only its first yet");
    assert!(!said(&mut running).contains(&WIDTH_NOT_SAVED.to_owned()));

    let woken_at = running.clock.get() + Duration::from_secs(1);
    running.clock.set(woken_at);
    running.engine.woken();
    assert_eq!(running.window.redraws_asked.get(), 2, "a frame for it");
    assert!(said(&mut running).contains(&WIDTH_NOT_SAVED.to_owned()));
    assert_eq!(
        running.engine.before_sleep(),
        Some(woken_at + SHOWN_FOR),
        "said at the moment the engine took it"
    );
}

// The families the renderer was told since the last look.
fn named(of: &Running) -> Vec<String> {
    let asked = of.asked();
    let families = asked.iter().filter_map(|asked| match asked {
        Asked::SetTerminalFace(family) => Some(family.clone()),
        Asked::Resize(_)
        | Asked::EndResize
        | Asked::SetScale(_)
        | Asked::SetInterfaceFamily(_)
        | Asked::SetInterfaceWeight(_)
        | Asked::Draw { .. } => None,
    });
    families.collect()
}

// The renderer's own, which the router never meets: the router says which
// font the window is to have, and the engine hands on one the renderer has
// not been told.
#[test]
fn a_font_the_settings_file_names_is_the_renderers_and_the_same_again_is_no_change() {
    let mut running = running();
    let read = || {
        News::Settings(SettingsRead::Taken {
            live: at_the_start(),
            theme: Box::new(default_theme()),
            theme_named: None,
            problems: Vec::new(),
            face: FaceNamed {
                family: "Courier".to_owned(),
                line_height: 1.5,
                ..FaceNamed::of(&Config::default())
            },
        })
    };
    running.messenger.tell(read());
    running.engine.woken();
    assert_eq!(named(&running), ["Courier"]);
    assert_eq!(running.window.redraws_asked.get(), 2, "a frame in it");
    assert!(said(&mut running).contains(&"settings applied".to_owned()));

    running.messenger.tell(read());
    running.engine.woken();
    assert_eq!(named(&running), [""; 0], "the renderer has it already");
    assert_eq!(running.window.redraws_asked.get(), 2, "and no frame");
}

// The first keep after the read is in the old cell: the renderer is told
// after it, and the panes are kept again before the frame is drawn.
#[test]
fn each_shell_learns_its_size_in_a_new_fonts_cell_in_the_turn_the_font_is_named() {
    let on = || {
        let window = WindowShape {
            size: SIZE,
            ..WINDOW
        };
        let (router, shells) = noting(window, Config::default().sidebar, &HalfItsSize);
        let pane = every_pane(&router)[0];
        (running_on(router), shells, pane)
    };
    let (mut on_a_screen, of_the_screen, its_pane) = on();
    on_a_screen.engine.input(Input::Scale(Scale(2.0)));
    let in_that_cell = of_the_screen.told_last(its_pane);
    assert!(in_that_cell.is_some());

    let (mut running, shells, pane) = on();
    assert_ne!(shells.told_last(pane), in_that_cell);
    running.messenger.tell(News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed {
            family: WIDE_FAMILY.to_owned(),
            ..FaceNamed::of(&Config::default())
        },
    }));
    running.engine.woken();
    assert_eq!(shells.told_last(pane), in_that_cell);
    assert_eq!(named(&running), [WIDE_FAMILY]);
    assert_eq!(running.window.redraws_asked.get(), 2, "one frame");
}

// A read that names the font Flux started on asks nothing of the renderer.
#[test]
fn the_font_flux_started_on_named_again_is_not_handed_to_the_renderer() {
    let mut running = running();
    running.messenger.tell(News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    }));
    running.engine.woken();
    assert_eq!(running.asked(), []);
    assert_eq!(running.window.redraws_asked.get(), 1, "only its first");
}

#[test]
fn woken_with_nothing_told_the_engine_asks_for_no_frame_and_nothing_else() {
    let mut running = running();
    running.engine.woken();
    assert_eq!(running.window.redraws_asked.get(), 1, "only its first");
    assert_eq!(running.asked(), []);
    assert_eq!(*running.window.pointers_shown.borrow(), []);
}

// As `Notices::say` puts one notice in place of another. The log has
// a line for each taken, of its kind and no more: the thread that
// told of it has said the rest.
#[test]
fn two_things_told_before_one_waking_are_both_taken_and_the_last_is_the_one_shown() {
    let mut running = running();
    running.messenger.tell(width_not_saved());
    running
        .messenger
        .tell(not_saved(theme_named("nord"), WriteError::NoFile));
    let ((), lines) = logged(|| running.engine.woken());
    let taken = (Level::Debug, "told of a setting not saved".to_owned());
    assert_eq!(lines, [taken.clone(), taken]);
    assert_eq!(running.window.redraws_asked.get(), 2, "one frame for both");
    let said = said(&mut running);
    assert!(said.contains(&THEME_NOT_SAVED.to_owned()), "{said:?}");
    assert!(!said.contains(&WIDTH_NOT_SAVED.to_owned()), "{said:?}");

    running.engine.woken();
    assert_eq!(running.window.redraws_asked.get(), 2, "each is taken once");
}

// The engine's own rule, whatever became of the wake.
#[test]
fn the_engine_does_not_sleep_on_news_it_has_not_looked_at() {
    let mut running = running();
    let t0 = running.clock.get();
    running.messenger.tell(width_not_saved());
    assert_eq!(running.engine.before_sleep(), Some(t0 + SHOWN_FOR));
    assert_eq!(running.window.redraws_asked.get(), 2);
    assert!(said(&mut running).contains(&WIDTH_NOT_SAVED.to_owned()));

    running.engine.woken();
    assert_eq!(
        running.window.redraws_asked.get(),
        2,
        "the wake that comes after finds nothing left"
    );
}

// News will come to hold what the person typed: the log names the
// kind of each and nothing it holds, at every level.
#[test]
fn no_line_of_the_log_holds_what_the_news_held() {
    const TYPED: &str = "s3cret";
    let mut running = running();
    running.messenger.tell(not_saved(
        theme_named(TYPED),
        WriteError::NotATable(TYPED.to_owned()),
    ));
    let ((), lines) = logged(|| running.engine.woken());
    assert_eq!(
        lines,
        [(Level::Debug, "told of a setting not saved".to_owned())]
    );
    assert!(said(&mut running).iter().any(|line| line.contains(TYPED)));
}

// A wake is not the person's doing: it comes while the window is
// dragged to a new size as at any other time, and an input is what
// ends that.
#[test]
fn a_wake_does_not_end_a_resize() {
    let mut running = running();
    running.engine.resized(PixelSize {
        width: 2000,
        height: 1200,
    });
    let _resized = running.asked();
    running.messenger.tell(width_not_saved());
    running.engine.woken();
    assert_eq!(running.asked(), []);
}
