use std::time::Duration;

use flux_config::WriteError;
use flux_engine::{NewFace, News, NotSaved, SettingsRead};
use flux_math::PixelSize;
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::default_theme;
use flux_window::App as _;
use log::Level;

use crate::engine::{Running, running};
use crate::fakes::Asked;
use crate::live::at_the_start;

const WIDTH_NOT_SAVED: &str = "[sidebar] width = 300 is not saved: the file is read-only";
const THEME_NOT_SAVED: &str = "[theme] name = \"nord\" is not saved: there is no file to change";

// What the thread that writes the settings file tells of a write
// it could not make.
fn not_saved(changes: &str, cause: WriteError) -> News {
    News::NotSaved(NotSaved {
        changes: changes.to_owned(),
        cause,
    })
}

fn width_not_saved() -> News {
    not_saved("[sidebar] width = 300", WriteError::ReadOnly)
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
        Asked::Resize(_) | Asked::EndResize | Asked::SetScale(_) | Asked::Draw { .. } => None,
    });
    families.collect()
}

// The renderer's own, which the router never sees: the engine hands the
// font on, and tells the router of it only where it was a change.
#[test]
fn a_font_the_settings_file_names_is_the_renderers_and_the_same_again_is_no_change() {
    let mut running = running();
    let read = || {
        News::Settings(SettingsRead::Taken {
            live: at_the_start(),
            theme: Box::new(default_theme()),
            problems: Vec::new(),
            face: Some(NewFace {
                family: "Courier".to_owned(),
                line_height: 1.5,
            }),
        })
    };
    running.messenger.tell(read());
    running.engine.woken();
    assert_eq!(named(&running), ["Courier"]);
    assert_eq!(running.window.redraws_asked.get(), 2, "a frame in it");
    assert!(said(&mut running).contains(&"settings applied".to_owned()));

    running.messenger.tell(read());
    running.engine.woken();
    assert_eq!(named(&running), ["Courier"], "the renderer is asked");
    assert_eq!(running.window.redraws_asked.get(), 2, "and has it already");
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
        .tell(not_saved("[theme] name = \"nord\"", WriteError::NoFile));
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
    running
        .messenger
        .tell(not_saved(TYPED, WriteError::NotATable(TYPED.to_owned())));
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
