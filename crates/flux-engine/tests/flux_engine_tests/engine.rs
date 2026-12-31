use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use flux_config::rows::{SIDEBAR_RAIL, WINDOW_HEIGHT, WINDOW_WIDTH, WINDOW_X, WINDOW_Y};
use flux_config::{Change, Config};
use flux_engine::{Engine, Inbox, Messenger, Parts, Router, SAME_PRESS, Saved, Wake, WindowShape};
use flux_input::{Button, Input, PointerShape, Press};
use flux_keys::{Action, Keymap};
use flux_math::{PixelSize, Point, Scale, Size};
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::{default_theme, typed};
use flux_window::{App as _, WindowFrame};

use crate::drive::{ON_THE_SEARCH, any_moment, chord_of, flux_with, handed, key_of};
use crate::fakes::{
    Asked, FakeClock, FakeRenderer, FakeSettings, FakeWindow, WindowRecord, widths,
};

pub(crate) const SIZE: Size = Size::new(1000.0, 600.0);
const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);
pub(crate) const ON_THE_EDGE: Point = Point::new(231.0, 300.0);
const IN_THE_MAIN_AREA: Point = Point::new(600.0, 300.0);
pub(crate) const LEFT_PRESS: Input = Input::Button {
    button: Button::Left,
    press: Press::Pressed,
};
pub(crate) const LEFT_RELEASE: Input = Input::Button {
    button: Button::Left,
    press: Press::Released,
};

// An engine on stand-ins, and what each of them was asked.
pub(crate) struct Running {
    pub(crate) engine: Engine<FakeWindow, FakeRenderer, FakeClock>,
    pub(crate) window: Rc<WindowRecord>,
    // The moment the engine's clock says, which stays until set.
    pub(crate) clock: Rc<Cell<Instant>>,
    renderer: Rc<RefCell<Vec<Asked>>>,
    // Whether the renderer has a frame to draw into: it has, until set.
    pub(crate) frames: Rc<Cell<bool>>,
    pub(crate) widths_saved: Rc<RefCell<Vec<Change>>>,
    // What another thread would tell the engine through, and how
    // often it asked for the loop to be woken. Nothing here wakes
    // the engine: a test calls `woken` as the loop would.
    pub(crate) messenger: Messenger,
    wakes: Arc<AtomicUsize>,
}

impl Running {
    // What the renderer was asked since the last look.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.renderer.take()
    }

    pub(crate) fn wakes_asked(&self) -> usize {
        self.wakes.load(Ordering::SeqCst)
    }
}

fn router() -> Router {
    flux_with(
        WindowShape {
            size: SIZE,
            buttons_width: 78.0,
        },
        Keymap::defaults(),
        Config::default().sidebar,
    )
}

pub(crate) fn running() -> Running {
    running_on(router())
}

// An engine on `router`, which was made for a window of `SIZE`.
pub(crate) fn running_on(router: Router) -> Running {
    let (window, window_record) = FakeWindow::new(SIZE);
    let (renderer, asked) = FakeRenderer::new();
    let frames = renderer.frames();
    let (settings, widths_saved) = FakeSettings::new();
    let saved = Saved::new(Some(Box::new(settings)), &Config::default());
    let (clock, moment) = FakeClock::new();
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&wakes);
    let (inbox, messenger) = Inbox::new(Wake::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let parts = Parts {
        window,
        renderer,
        clock,
    };
    Running {
        engine: Engine::new(parts, router, saved, inbox),
        window: window_record,
        clock: moment,
        renderer: asked,
        frames,
        widths_saved,
        messenger,
        wakes,
    }
}

#[test]
fn a_new_engine_asks_for_its_first_frame_and_draws_nothing_yet() {
    let running = running();
    assert_eq!(running.window.redraws_asked.get(), 1);
    assert_eq!(running.asked(), []);
    assert_eq!(*running.window.pointers_shown.borrow(), []);
    assert!(!running.engine.quitting());
}

#[test]
fn an_input_asks_for_a_frame_only_when_it_changes_what_is_drawn() {
    let mut running = running();
    running.engine.input(Input::PointerMoved(ON_THE_FIRST_ROW));
    assert_eq!(running.window.redraws_asked.get(), 2, "the row is marked");
    let along_the_row = Point::new(120.0, 85.0);
    running.engine.input(Input::PointerMoved(along_the_row));
    assert_eq!(running.window.redraws_asked.get(), 2, "the same row");
    let drawn = running.asked();
    assert!(
        !drawn
            .iter()
            .any(|asked| matches!(asked, Asked::Draw { .. })),
        "a frame is asked for, and drawn when the window says: {drawn:?}"
    );
}

#[test]
fn a_draw_hands_the_renderer_the_themes_background_and_the_routers_list() {
    let mut running = running();
    running.engine.draw();
    assert_eq!(
        running.asked(),
        [Asked::Draw {
            background: default_theme().background,
            list: router().draw_list(handed(Instant::now())),
        }]
    );
}

// Drawn inside the resize, not on a later frame: a frame of the
// old size would be stretched to fit meanwhile.
#[test]
fn a_resize_fits_the_renderer_and_the_router_and_draws_at_once() {
    let mut running = running();
    let smaller = Size::new(800.0, 500.0);
    running.window.size.set(smaller);
    running.engine.resized(PixelSize {
        width: 1600,
        height: 1000,
    });
    let mut fitted = router();
    fitted.resize(smaller, any_moment());
    assert_eq!(
        running.asked(),
        [
            Asked::Resize(PixelSize {
                width: 1600,
                height: 1000,
            }),
            Asked::Draw {
                background: default_theme().background,
                list: fitted.draw_list(handed(Instant::now())),
            },
        ]
    );
    assert_eq!(
        running.window.redraws_asked.get(),
        1,
        "no later frame asked"
    );
}

// winit does not say when a resize ends: the first input after one
// is the end, before that input is anything else.
#[test]
fn every_input_ends_a_resize_before_it_does_anything_else() {
    let mut running = running();
    running.engine.resized(PixelSize {
        width: 2000,
        height: 1200,
    });
    let _resized = running.asked();
    running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(running.asked(), [Asked::EndResize]);
    running.engine.input(Input::Scale(Scale(1.0)));
    assert_eq!(
        running.asked(),
        [Asked::EndResize, Asked::SetScale(Scale(1.0))],
        "a new scale reaches the renderer"
    );
}

#[test]
fn the_window_is_told_the_pointers_shape_only_when_it_changes() {
    let mut running = running();
    running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(
        *running.window.pointers_shown.borrow(),
        [],
        "an arrow already"
    );
    running.engine.input(Input::PointerMoved(ON_THE_EDGE));
    let along_the_edge = Point::new(231.0, 340.0);
    running.engine.input(Input::PointerMoved(along_the_edge));
    assert_eq!(
        *running.window.pointers_shown.borrow(),
        [PointerShape::SplitAcross]
    );
    running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(
        *running.window.pointers_shown.borrow(),
        [PointerShape::SplitAcross, PointerShape::Arrow]
    );
    assert_eq!(
        running.window.redraws_asked.get(),
        1,
        "the pointer's shape is the window's to show: no frame is asked for"
    );
}

#[test]
fn a_width_dragged_to_is_saved_when_the_edge_is_let_go_and_not_on_the_way() {
    let mut running = running();
    running.engine.input(Input::PointerMoved(ON_THE_EDGE));
    running.engine.input(LEFT_PRESS);
    for x in [260.0, 290.0, 300.0] {
        running
            .engine
            .input(Input::PointerMoved(Point::new(x, 300.0)));
    }
    assert_eq!(*running.widths_saved.borrow(), [], "still held");
    running.engine.input(LEFT_RELEASE);
    assert_eq!(*running.widths_saved.borrow(), widths(&[300.0]));
    running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(
        *running.widths_saved.borrow(),
        widths(&[300.0]),
        "saved once"
    );
}

#[test]
fn a_drag_cut_short_by_the_window_losing_the_keyboard_is_saved_too() {
    let mut running = running();
    running.engine.input(Input::PointerMoved(ON_THE_EDGE));
    running.engine.input(LEFT_PRESS);
    running
        .engine
        .input(Input::PointerMoved(Point::new(180.0, 300.0)));
    running.engine.input(Input::FocusLost);
    assert_eq!(*running.widths_saved.borrow(), widths(&[180.0]));
}

// Flux opens as it was left (Matt, 2026-12-31): the rail's key has the
// file say so, where the old Flux's changed the form until Flux closed.
#[test]
fn a_change_to_a_rail_and_back_saves_each_and_never_the_rail_s_own_width() {
    let mut running = running();
    let chord = chord_of(Action::SidebarRail);
    running.engine.input(Input::Modifiers(chord.modifiers));
    let frames = running.window.redraws_asked.get();
    for (changes, is_a_rail) in [(1, true), (2, false)] {
        running.engine.input(key_of(chord));
        assert_eq!(running.window.redraws_asked.get(), frames + changes);
        assert_eq!(
            running.widths_saved.borrow().last(),
            Some(&SIDEBAR_RAIL.set_to(is_a_rail))
        );
    }
    assert_eq!(running.widths_saved.borrow().len(), 2, "and no width");
}

// At a quit alone (Matt, 2026-12-31): a window dragged is somewhere new
// hundreds of times, and each would write the settings file.
#[test]
fn the_window_s_size_and_place_are_saved_at_a_quit_and_at_no_other_time() {
    let mut running = running();
    let left_at = WindowFrame {
        size: Size::new(1000.0, 700.0),
        place: Some(Point::new(60.0, 80.0)),
    };
    running.window.frame.set(Some(left_at));
    running.engine.input(Input::FocusGained);
    running.engine.pick(Action::NewTab);
    assert_eq!(*running.widths_saved.borrow(), [], "it has not quit");
    running.engine.pick(Action::Quit);
    assert!(running.engine.quitting());
    let saved = [
        WINDOW_WIDTH.set_to(1000),
        WINDOW_HEIGHT.set_to(700),
        WINDOW_X.set_to(60.0),
        WINDOW_Y.set_to(80.0),
    ];
    assert_eq!(*running.widths_saved.borrow(), saved);
    running.engine.input(Input::FocusLost);
    assert_eq!(*running.widths_saved.borrow(), saved, "and once");
}

// As the system ends Flux with no word of the app's, at a quit from the
// Dock or a log out: the window hands on the close button's request.
#[test]
fn a_quit_the_system_asks_for_saves_the_window_as_any_quit_does() {
    let mut running = running();
    let left_at = WindowFrame {
        size: Size::new(1000.0, 700.0),
        place: Some(Point::new(-60.0, 80.0)),
    };
    running.window.frame.set(Some(left_at));
    running.engine.input(Input::QuitRequested);
    assert!(running.engine.quitting());
    assert_eq!(
        *running.widths_saved.borrow(),
        [
            WINDOW_WIDTH.set_to(1000),
            WINDOW_HEIGHT.set_to(700),
            WINDOW_X.set_to(-60.0),
            WINDOW_Y.set_to(80.0),
        ]
    );
}

// Three splits across: in a window this wide the third is refused,
// which is said on screen.
fn refuse_a_split(running: &mut Running) {
    let chord = chord_of(Action::SplitRight);
    running.engine.input(Input::Modifiers(chord.modifiers));
    for _ in 0..3_u8 {
        running.engine.input(key_of(chord));
    }
}

const TOO_SMALL: &str = "the pane in focus is too small to split";

// Whether the frame the engine draws now says a split was refused.
fn draws_the_notice(running: &mut Running) -> bool {
    let _before = running.asked();
    running.engine.draw();
    running.asked().iter().any(|asked| match asked {
        Asked::Draw { list, .. } => list.texts().any(|text| text.content == TOO_SMALL),
        Asked::Resize(_)
        | Asked::EndResize
        | Asked::SetScale(_)
        | Asked::SetInterfaceFamily(_)
        | Asked::SetInterfaceWeight(_)
        | Asked::SetTerminalFace(_) => false,
    })
}

#[test]
fn with_nothing_on_a_clock_the_engine_asks_for_no_waking_and_no_frame() {
    let mut running = running();
    assert_eq!(running.engine.before_sleep(), None);
    assert_eq!(running.window.redraws_asked.get(), 1, "only its first");
}

#[test]
fn the_engine_asks_to_be_woken_when_a_notice_is_due_down_and_then_for_one_frame() {
    let mut running = running();
    let t0 = running.clock.get();
    refuse_a_split(&mut running);
    let frames = running.window.redraws_asked.get();
    assert_eq!(running.engine.before_sleep(), Some(t0 + SHOWN_FOR));
    running.clock.set(t0 + Duration::from_secs(3));
    assert_eq!(
        running.engine.before_sleep(),
        Some(t0 + SHOWN_FOR),
        "woken early by something else: the same moment"
    );
    assert_eq!(running.window.redraws_asked.get(), frames, "still up");
    running.clock.set(t0 + SHOWN_FOR);
    assert_eq!(
        running.engine.before_sleep(),
        None,
        "nothing more to wake for"
    );
    assert_eq!(running.window.redraws_asked.get(), frames + 1);
    assert_eq!(running.engine.before_sleep(), None);
    assert_eq!(running.window.redraws_asked.get(), frames + 1, "one frame");
}

#[test]
fn an_input_and_a_frame_are_as_of_the_moment_the_clock_says() {
    let mut running = running();
    let t0 = running.clock.get();
    refuse_a_split(&mut running);
    assert!(draws_the_notice(&mut running));
    running.clock.set(t0 + Duration::from_secs(3));
    assert!(draws_the_notice(&mut running));
    running.clock.set(t0 + SHOWN_FOR);
    assert!(!draws_the_notice(&mut running), "its time is up");
}

#[test]
fn the_engine_is_quitting_once_the_router_is() {
    let mut running = running();
    running.engine.input(Input::QuitRequested);
    assert!(running.engine.quitting());
}

// How many tabs the frame the engine draws now has rows for.
fn rows_drawn(running: &mut Running) -> usize {
    let _before = running.asked();
    running.engine.draw();
    running
        .asked()
        .iter()
        .map(|asked| match asked {
            Asked::Draw { list, .. } => list.texts().filter(|text| text.content == "~").count(),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_)
            | Asked::SetScale(_)
            | Asked::SetTerminalFace(_) => 0,
        })
        .sum()
}

#[test]
fn a_line_picked_in_the_menu_bar_runs_its_action_and_asks_for_a_frame() {
    let mut running = running();
    assert_eq!(rows_drawn(&mut running), 1);
    running.engine.pick(Action::NewTab);
    assert_eq!(running.window.redraws_asked.get(), 2);
    assert_eq!(rows_drawn(&mut running), 2);
    running.engine.pick(Action::Quit);
    assert!(running.engine.quitting());
}

// As an input does: macOS sends nothing but sizes while a window
// is dragged to a new size, so a pick is the end of that.
#[test]
fn a_pick_ends_a_resize_before_it_does_anything_else() {
    let mut running = running();
    running.engine.resized(PixelSize {
        width: 2000,
        height: 1200,
    });
    let _resized = running.asked();
    running.engine.pick(Action::ToggleSidebar);
    assert_eq!(running.asked(), [Asked::EndResize]);
}

// The system may send one press of a chord as the key and as the
// menu's pick. The engine hands the router the clock's moment
// with each, so the router can tell one press from two.
#[test]
fn a_key_and_its_pick_at_one_moment_run_once_and_a_moment_later_twice() {
    let mut running = running();
    let chord = chord_of(Action::NewTab);
    running.engine.input(Input::Modifiers(chord.modifiers));
    running.engine.input(key_of(chord));
    running.engine.pick(Action::NewTab);
    assert_eq!(rows_drawn(&mut running), 2, "one press, one tab");
    assert_eq!(running.window.redraws_asked.get(), 2, "and one frame");
    running.clock.set(running.clock.get() + SAME_PRESS);
    running.engine.pick(Action::NewTab);
    assert_eq!(rows_drawn(&mut running), 3, "another press");
}

// At every level: `logged` keeps trace and debug lines too. A key is
// logged as an input, and the line says only that it typed.
#[test]
fn no_line_of_the_log_holds_what_a_key_typed() {
    const SECRET: &str = "s3cret";
    let mut running = running();
    running.engine.input(Input::PointerMoved(ON_THE_SEARCH));
    running.engine.input(LEFT_PRESS);
    running.engine.input(LEFT_RELEASE);
    let ((), lines) = logged(|| running.engine.input(Input::Key(typed(SECRET))));
    assert!(
        lines.iter().any(|(_, line)| line.starts_with("input: Key")),
        "the key is logged"
    );
    assert!(
        !lines.iter().any(|(_, line)| line.contains(SECRET)),
        "what was typed is in the log"
    );
    let ((), of_a) = logged(|| running.engine.input(Input::Key(typed("a"))));
    for letter in SECRET.chars().map(String::from) {
        let ((), of_the_letter) = logged(|| running.engine.input(Input::Key(typed(&letter))));
        assert!(
            of_the_letter == of_a,
            "the log says which character was typed"
        );
    }
}
