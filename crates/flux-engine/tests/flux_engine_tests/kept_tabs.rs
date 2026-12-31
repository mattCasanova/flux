// The tabs are kept for the next start: when the session is asked to
// save them, and when it is not.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_engine::{KeptTabs, Router, SavedSession};
use flux_input::Input;
use flux_keys::Action;
use flux_mux::{Layout, NodeLayout, TabLayout};
use flux_session::{Saver, Session};
use flux_testdir::Scratch;
use flux_testscene::HOME;
use flux_window::App as _;

use crate::drive::{WINDOW, any_moment, start};
use crate::engine::{Running, running};

const A_SECOND: Duration = Duration::from_secs(1);
const NOT_YET: Duration = Duration::from_millis(999);

#[derive(Clone, Debug, PartialEq)]
enum Asked {
    Save(Layout),
    Forget,
    Survived,
}

// Notes what it is asked and writes nothing. While `gone` it takes
// nothing, as a session whose thread has ended.
#[derive(Debug, Default)]
struct Noted {
    asked: RefCell<Vec<Asked>>,
    gone: Cell<bool>,
    // The last save failed, and nobody has asked since.
    unsaved: Cell<bool>,
}

impl Noted {
    fn asked(&self) -> Vec<Asked> {
        self.asked.take()
    }
}

#[derive(Debug)]
struct NotingSession(Rc<Noted>);

impl NotingSession {
    fn note(&self, asked: Asked) -> bool {
        if self.0.gone.get() {
            return false;
        }
        self.0.asked.borrow_mut().push(asked);
        true
    }
}

impl SavedSession for NotingSession {
    fn save(&self, tabs: Layout) -> bool {
        self.note(Asked::Save(tabs))
    }

    fn forget(&self) -> bool {
        self.note(Asked::Forget)
    }

    fn survived(&self) -> bool {
        self.note(Asked::Survived)
    }

    fn unsaved(&self) -> bool {
        self.0.unsaved.replace(false)
    }
}

fn kept(restored: bool) -> (KeptTabs, Rc<Noted>) {
    let noted = Rc::new(Noted::default());
    let session = NotingSession(Rc::clone(&noted));
    (KeptTabs::new(Box::new(session), restored), noted)
}

fn tabs(count: usize) -> Layout {
    let tab = TabLayout {
        focus: 0,
        root: NodeLayout::Pane {
            folder: Some(PathBuf::from(HOME)),
        },
    };
    Layout {
        current: count - 1,
        tabs: vec![tab; count],
    }
}

fn saved(count: usize) -> Asked {
    Asked::Save(tabs(count))
}

#[test]
fn the_first_look_saves_at_once_and_a_look_at_the_same_tabs_saves_nothing() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    assert_eq!(noted.asked(), [saved(1)]);
    assert_eq!(kept.next_wake(), None);
    kept.look(|| Some(tabs(1)), false, now + A_SECOND);
    kept.tick(|| Some(tabs(1)), now + 2 * A_SECOND);
    assert_eq!(noted.asked(), []);
    assert_eq!(kept.next_wake(), None);
}

#[test]
fn a_change_waits_a_second_and_those_that_come_in_the_wait_are_one_save() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    kept.look(|| Some(tabs(2)), false, now);
    assert_eq!(kept.next_wake(), Some(now + A_SECOND));
    kept.look(|| Some(tabs(3)), false, now + NOT_YET);
    assert_eq!(
        kept.next_wake(),
        Some(now + A_SECOND),
        "the wait is not begun again"
    );
    kept.tick(|| Some(tabs(3)), now + NOT_YET);
    assert_eq!(noted.asked(), [], "not yet");
    kept.tick(|| Some(tabs(3)), now + A_SECOND);
    assert_eq!(noted.asked(), [saved(3)]);
    assert_eq!(kept.next_wake(), None);
    kept.tick(|| Some(tabs(3)), now + 2 * A_SECOND);
    assert_eq!(noted.asked(), [], "once");
}

#[test]
fn tabs_put_back_as_they_were_in_the_wait_are_not_saved_again() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    kept.look(|| Some(tabs(2)), false, now);
    kept.look(|| Some(tabs(1)), false, now);
    kept.tick(|| Some(tabs(1)), now + A_SECOND);
    assert_eq!(noted.asked(), []);
    assert_eq!(kept.next_wake(), None);
}

#[test]
fn a_quit_saves_at_once_and_does_not_save_what_is_saved() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    kept.look(|| Some(tabs(2)), false, now);
    let _the_first = noted.asked();
    kept.look(|| Some(tabs(2)), true, now);
    assert_eq!(noted.asked(), [saved(2)]);
    assert_eq!(kept.next_wake(), None, "nothing is left to wait for");
    kept.look(|| Some(tabs(2)), true, now);
    assert_eq!(noted.asked(), []);
}

#[test]
fn with_no_tab_left_the_session_is_forgotten() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    kept.look(|| None, true, now);
    assert_eq!(noted.asked(), [Asked::Forget]);
}

// They are on disk as they were taken. The shells are new, so what
// closes a pane before a person does anything is a shell that failed.
#[test]
fn tabs_taken_at_the_start_are_as_taken_until_a_person_does_something() {
    let (mut kept, noted) = kept(true);
    let now = Instant::now();
    kept.look(|| Some(tabs(3)), false, now);
    kept.look(|| Some(tabs(2)), false, now);
    kept.tick(|| Some(tabs(2)), now + A_SECOND);
    assert_eq!(
        noted.asked(),
        [],
        "a pane closed with no shell is not saved"
    );
    assert_eq!(kept.next_wake(), None);
    for no_doing_of_theirs in [Input::FocusGained, Input::Shown, Input::PointerLeft] {
        let never = || -> Option<Layout> { panic!("no picture is made for it") };
        kept.before(&no_doing_of_theirs, never);
    }
    kept.look(|| Some(tabs(1)), false, now);
    assert_eq!(noted.asked(), []);
}

#[test]
fn what_a_person_changes_in_tabs_that_were_taken_is_saved_and_only_that() {
    let (mut kept, noted) = kept(true);
    let now = Instant::now();
    kept.look(|| Some(tabs(2)), false, now);
    kept.before(&Input::QuitRequested, || Some(tabs(2)));
    kept.look(|| Some(tabs(2)), false, now);
    assert_eq!(noted.asked(), [], "they changed nothing");
    assert_eq!(kept.next_wake(), None);
    kept.before(&Input::QuitRequested, || panic!("asked at the first only"));
    kept.look(|| Some(tabs(3)), false, now);
    assert_eq!(kept.next_wake(), Some(now + A_SECOND));
    kept.tick(|| Some(tabs(3)), now + A_SECOND);
    assert_eq!(noted.asked(), [Asked::Survived, saved(3)]);
}

#[test]
fn a_pick_in_the_menu_bar_is_a_persons_doing() {
    let (mut kept, noted) = kept(true);
    kept.before_a_pick(|| Some(tabs(2)));
    kept.look(|| Some(tabs(3)), true, Instant::now());
    assert_eq!(noted.asked(), [Asked::Survived, saved(3)]);
}

#[test]
fn flux_survived_the_tabs_it_took_at_the_first_frame_shown_and_says_so_once() {
    let (mut kept, noted) = kept(true);
    let now = Instant::now();
    kept.look(|| Some(tabs(2)), false, now);
    kept.shown();
    assert_eq!(noted.asked(), [Asked::Survived]);
    kept.shown();
    kept.before(&Input::QuitRequested, || Some(tabs(2)));
    kept.look(|| Some(tabs(2)), true, now);
    assert_eq!(noted.asked(), [], "and a quit with no change saves nothing");
}

#[test]
fn a_quit_before_any_frame_says_flux_survived_the_tabs_it_took() {
    let (mut kept, noted) = kept(true);
    kept.look(|| Some(tabs(2)), true, Instant::now());
    assert_eq!(noted.asked(), [Asked::Survived]);
}

// Each shell ended a moment after it started, the last pane took Flux
// with it, and the tabs it took are what the next start is to open with.
#[test]
fn a_start_at_which_every_shell_ends_removes_nothing() {
    let (mut kept, noted) = kept(true);
    let now = Instant::now();
    kept.look(|| Some(tabs(3)), false, now);
    kept.shown();
    kept.look(|| Some(tabs(1)), false, now);
    kept.look(|| None, true, now);
    assert_eq!(noted.asked(), [Asked::Survived], "and no forgetting");
}

#[test]
fn tabs_that_were_not_taken_are_not_said_to_be_survived() {
    let (mut kept, noted) = kept(false);
    kept.shown();
    kept.look(|| Some(tabs(1)), true, Instant::now());
    assert_eq!(noted.asked(), [saved(1)]);
}

// The tabs are as they were, and are still not on disk.
#[test]
fn a_save_that_failed_is_handed_over_again_after_the_wait() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    noted.unsaved.set(true);
    kept.look(|| Some(tabs(1)), false, now);
    assert_eq!(noted.asked(), [], "not at every key");
    assert_eq!(kept.next_wake(), Some(now + A_SECOND));
    kept.tick(|| Some(tabs(1)), now + A_SECOND);
    assert_eq!(noted.asked(), [saved(1)]);
    kept.look(|| Some(tabs(1)), false, now + A_SECOND);
    assert_eq!(kept.next_wake(), None, "that one worked");
}

#[test]
fn a_save_that_failed_is_handed_over_again_at_a_quit() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    noted.unsaved.set(true);
    kept.look(|| Some(tabs(1)), true, now);
    assert_eq!(noted.asked(), [saved(1)]);
}

#[test]
fn with_no_session_the_tabs_are_never_asked_for() {
    let mut kept = KeptTabs::none();
    let now = Instant::now();
    let never = || -> Option<Layout> { panic!("no picture is made for no one") };
    kept.look(never, false, now);
    kept.look(never, true, now);
    kept.tick(never, now + A_SECOND);
    kept.shown();
    assert_eq!(kept.next_wake(), None);
    assert!(!kept.gave_up(), "it never kept any");
}

#[test]
fn a_session_that_takes_no_more_is_asked_no_more() {
    let (mut kept, noted) = kept(false);
    let now = Instant::now();
    kept.look(|| Some(tabs(1)), false, now);
    let _the_first = noted.asked();
    noted.gone.set(true);
    assert!(!kept.gave_up());
    kept.look(|| Some(tabs(2)), true, now);
    noted.gone.set(false);
    let never = || -> Option<Layout> { panic!("no picture is made for no one") };
    kept.look(never, true, now);
    assert_eq!(noted.asked(), []);
    assert!(kept.gave_up(), "for a person to be told");
    assert!(!kept.gave_up(), "once");
}

fn keeping(restored: bool) -> (Running, Rc<Noted>) {
    let mut running = running();
    let (kept, noted) = kept(restored);
    running.engine.keep_tabs_with(kept);
    (running, noted)
}

fn press(running: &mut Running, action: Action) {
    running.engine.pick(action);
}

#[test]
fn the_engine_saves_its_tabs_at_the_first_change_and_a_second_after_each_one_since() {
    let (mut running, noted) = keeping(false);
    running.engine.input(Input::FocusGained);
    assert_eq!(noted.asked(), [saved(1)]);
    assert_eq!(running.engine.before_sleep(), None);
    let now = running.clock.get();
    press(&mut running, Action::NewTab);
    press(&mut running, Action::NewTab);
    assert_eq!(noted.asked(), []);
    assert_eq!(
        running.engine.before_sleep(),
        Some(now + A_SECOND),
        "the loop is woken for it"
    );
    running.clock.set(now + A_SECOND);
    assert_eq!(running.engine.before_sleep(), None);
    assert_eq!(noted.asked(), [saved(3)]);
}

#[test]
fn the_engine_saves_its_tabs_as_it_quits_and_forgets_them_when_the_last_is_closed() {
    let (mut running, noted) = keeping(false);
    press(&mut running, Action::NewTab);
    let _the_first = noted.asked();
    press(&mut running, Action::NewTab);
    press(&mut running, Action::Quit);
    assert!(running.engine.quitting());
    assert_eq!(noted.asked(), [saved(3)]);

    let (mut closing, forgot) = keeping(false);
    closing.engine.input(Input::FocusGained);
    let _its_first = forgot.asked();
    press(&mut closing, Action::CloseTab);
    assert!(closing.engine.quitting());
    assert_eq!(forgot.asked(), [Asked::Forget]);
}

#[test]
fn the_engine_says_it_survived_the_tabs_it_took_once_a_frame_of_them_is_shown() {
    let (mut running, noted) = keeping(true);
    assert_eq!(noted.asked(), []);
    // As at a launch on a Mac: a draw is asked for with no frame to
    // draw into.
    running.frames.set(false);
    running.engine.draw();
    assert_eq!(noted.asked(), [], "a frame drawn into nothing is no proof");
    running.frames.set(true);
    running.engine.draw();
    running.engine.draw();
    assert_eq!(noted.asked(), [Asked::Survived]);
}

#[test]
fn the_engine_saves_tabs_it_took_only_once_a_person_has_changed_them() {
    let (mut running, noted) = keeping(true);
    let later = running.clock.get() + A_SECOND;
    running.engine.input(Input::FocusGained);
    running.clock.set(later);
    let _none = running.engine.before_sleep();
    assert_eq!(noted.asked(), [], "they are on disk as taken");
    press(&mut running, Action::NewTab);
    running.clock.set(later + A_SECOND);
    let _again = running.engine.before_sleep();
    let asked = noted.asked();
    assert_eq!(asked.first(), Some(&Asked::Survived));
    assert!(matches!(asked.get(1), Some(Asked::Save(_))), "{asked:?}");
}

#[test]
fn the_engine_says_on_screen_that_a_session_which_takes_no_more_keeps_no_tabs() {
    let (mut running, noted) = keeping(false);
    noted.gone.set(true);
    let redraws = running.window.redraws_asked.get();
    running.engine.input(Input::FocusGained);
    assert_eq!(running.window.redraws_asked.get(), redraws + 1);
    let _before = running.asked();
    running.engine.draw();
    let said: Vec<String> = running
        .asked()
        .iter()
        .flat_map(|asked| match asked {
            crate::fakes::Asked::Draw { list, .. } => {
                list.texts().map(|text| text.content.clone()).collect()
            }
            _ => Vec::new(),
        })
        .collect();
    assert!(
        said.iter()
            .any(|text| text == "could not save the tabs: see the log"),
        "{said:?}"
    );
}

// The whole way round, on the real file and the real thread: an engine
// gone has its tabs on disk, and the next Flux to claim them opens with
// them.
#[test]
fn the_tabs_an_engine_quit_with_are_the_tabs_the_next_one_opens_with() {
    let state = Scratch::for_this_test(&[]);
    let folder = state.path().join("session");
    let claim = || {
        Session::claim(state.path(), &folder)
            .unwrap_or_else(|error| panic!("{error}"))
            .unwrap_or_else(|| panic!("no other holds it"))
    };
    let saver = Saver::start(claim(), |saved| {
        assert!(saved.is_ok(), "{saved:?}");
    })
    .unwrap_or_else(|error| panic!("{error}"));
    let mut running = running();
    running
        .engine
        .keep_tabs_with(KeptTabs::new(Box::new(saver), false));
    press(&mut running, Action::NewTab);
    press(&mut running, Action::NewTab);
    press(&mut running, Action::PrevTab);
    press(&mut running, Action::Quit);
    assert!(running.engine.quitting());
    drop(running);

    let next = claim();
    let taken = next.take().unwrap_or_else(|error| panic!("{error}"));
    let taken = taken.unwrap_or_else(|| panic!("tabs were saved"));
    assert_eq!(
        taken,
        Layout {
            current: 1,
            ..tabs(3)
        }
    );
    let sidebar = flux_config::Config::default().sidebar;
    let opened = Router::with_tabs(
        start(WINDOW, flux_keys::Keymap::defaults(), sidebar),
        &taken,
        any_moment(),
    );
    assert_eq!(opened.tabs().tabs().len(), 3);
    assert_eq!(opened.tabs().current(), 1);
    assert_eq!(opened.layout(), Some(taken));
}
