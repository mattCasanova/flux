use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_config::{Config, Sidebar};
use flux_engine::Router;
use flux_input::{Input, NamedKey, PointerShape, Wheel};
use flux_keys::Action;
use flux_math::Point;
use flux_mux::Tab;
use flux_testscene::{HalfItsSize, named, typed};
use flux_window::App as _;

use crate::drive::{
    LEFT_PRESS, LEFT_RELEASE, RIGHT_PRESS, WINDOW, any_moment, chord_of, every_pane, flux_with,
    handed, key_of, noting,
};
use crate::engine::running_on;
use crate::fakes::ShellsRecord;

const TRAVEL: Duration = Duration::from_millis(170);
const FRAME: Duration = Duration::from_millis(16);
const ON_THE_RAIL: Point = Point::new(24.0, 300.0);
const ON_THE_FIRST_SLOT: Point = Point::new(24.0, 90.0);
// Under the rows: on the panel while the rail is open, and on the
// pane beside it while it is closed.
const OVER_THE_PANE: Point = Point::new(150.0, 300.0);
const ON_THE_FIELD: Point = Point::new(100.0, 51.0);
const FAR_FROM_IT: Point = Point::new(600.0, 300.0);
const RAIL: f32 = 48.0;
const FULL: f32 = 230.0;

fn as_a_rail() -> Sidebar {
    Sidebar {
        rail: true,
        ..Config::default().sidebar
    }
}

// Flux with its sidebar a rail, its clock in the test's hand, and
// its shells noting what they are told.
struct Slide {
    router: Router,
    shells: Rc<ShellsRecord>,
    now: Instant,
}

impl Slide {
    fn new() -> Self {
        Self::with(as_a_rail())
    }

    fn with(sidebar: Sidebar) -> Self {
        let (router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
        Self {
            router,
            shells,
            now: Instant::now(),
        }
    }

    // Its pointer on the rail, and long enough for it to open.
    fn open() -> Self {
        let mut slide = Self::new();
        assert!(slide.point(ON_THE_RAIL));
        slide.settle();
        assert!(slide.is_as_wide_as(FULL));
        slide
    }

    fn give(&mut self, input: Input) -> bool {
        self.router.input(input, handed(self.now))
    }

    fn point(&mut self, at: Point) -> bool {
        self.give(Input::PointerMoved(at))
    }

    fn run(&mut self, action: Action) {
        self.router.run(action, handed(self.now));
    }

    fn settle(&mut self) {
        self.now += TRAVEL;
        let _drawn = self.router.tick(self.now);
    }

    fn width(&self) -> f32 {
        let panel = self.router.theme().ui.tab_bg;
        self.router
            .draw_list(handed(self.now))
            .rects()
            .find(|&(_, color)| color == panel)
            .map_or(0.0, |(rect, _)| rect.size.width)
    }

    fn is_as_wide_as(&self, width: f32) -> bool {
        (self.width() - width).abs() < f32::EPSILON
    }

    fn shape(&self) -> PointerShape {
        self.router.pointer_shape(handed(self.now))
    }
}

#[test]
fn the_pointer_on_the_rail_opens_it_and_leaving_closes_it_and_no_shell_is_told_a_size() {
    let mut slide = Slide::new();
    assert!(slide.is_as_wide_as(RAIL));
    assert!(slide.point(ON_THE_RAIL));
    slide.now += TRAVEL / 2;
    let half = slide.width();
    assert!(half > 200.0 && half < FULL, "{half}");
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    let _on_the_panel = slide.point(OVER_THE_PANE);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL), "over the pane, and still on it");
    assert!(slide.point(FAR_FROM_IT));
    slide.now += TRAVEL / 2;
    let closing = slide.width();
    assert!(closing > RAIL && closing < 100.0, "{closing}");
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
    assert_eq!(slide.shells.told(), []);
}

#[test]
fn the_clock_draws_it_every_16_ms_and_once_at_rest_and_then_wakes_for_nothing() {
    let mut slide = Slide::new();
    assert_eq!(slide.router.next_wake(slide.now), None);
    let _set_off = slide.point(ON_THE_RAIL);
    let arrives = slide.now + TRAVEL;
    let mut frames = 0_u16;
    while let Some(next) = slide.router.next_wake(slide.now) {
        assert!(next <= slide.now + FRAME, "a frame every 16 ms");
        assert!(!slide.router.tick(slide.now), "nothing is due yet");
        slide.now = next;
        assert!(slide.router.tick(slide.now));
        frames += 1;
    }
    assert_eq!(slide.now, arrives);
    assert_eq!(frames, 11, "170 ms in sixteens, the last cut short");
    assert!(!slide.router.tick(slide.now + FRAME));
    assert_eq!(slide.router.next_wake(slide.now + FRAME), None);
}

#[test]
fn the_pointer_leaving_the_window_closes_it() {
    let mut slide = Slide::open();
    assert!(slide.give(Input::PointerLeft));
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
}

#[test]
fn a_press_on_a_tab_selects_it_and_the_rail_stays_until_the_pointer_leaves() {
    let mut slide = Slide::new();
    slide.run(Action::NewTab);
    let _set_off = slide.point(ON_THE_FIRST_SLOT);
    slide.settle();
    // Short of the buttons that float over its end.
    let _along_the_row = slide.point(Point::new(120.0, 90.0));
    assert!(slide.give(LEFT_PRESS));
    assert_eq!(slide.router.tabs().current(), 0);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
}

// Two panes, the left one under the open rail, and the right one in
// focus.
#[test]
fn nothing_done_on_the_blank_of_an_open_rail_reaches_the_pane_under_it() {
    let mut slide = Slide::open();
    slide.run(Action::SplitRight);
    let focus = |of: &Slide| of.router.tabs().current_tab().map(Tab::focus);
    let before = focus(&slide);
    let _on_the_blank = slide.point(OVER_THE_PANE);
    assert!(!slide.give(LEFT_PRESS));
    let _released = slide.give(LEFT_RELEASE);
    assert_eq!(focus(&slide), before);
    assert!(!slide.give(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 })));
    assert_eq!(slide.shells.scrolled(), []);
    assert!(slide.is_as_wide_as(FULL));
}

// The old Flux's: the person saw the edge a frame ago, and presses
// where the panel is about to be.
#[test]
fn ahead_of_the_opening_edge_a_press_and_the_wheel_are_the_rail_s_and_not_the_pane_s() {
    let mut slide = Slide::new();
    slide.run(Action::NewTab);
    slide.run(Action::SplitRight);
    let focus = |of: &Slide| of.router.tabs().current_tab().map(Tab::focus);
    let before = focus(&slide);
    let _set_off = slide.point(ON_THE_RAIL);
    slide.now += FRAME;
    let _ahead = slide.point(OVER_THE_PANE);
    assert!(slide.width() < OVER_THE_PANE.x, "not there yet");
    let _nothing = slide.give(LEFT_PRESS);
    let _released = slide.give(LEFT_RELEASE);
    let _turned = slide.give(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 }));
    assert_eq!(focus(&slide), before, "no pane under it took the focus");
    assert_eq!(slide.shells.scrolled(), []);
    let _along_the_first_row = slide.point(Point::new(200.0, 90.0));
    assert!(slide.width() < 200.0);
    assert!(slide.give(LEFT_PRESS));
    assert_eq!(slide.router.tabs().current(), 0, "the tab coming there");
}

// The gap between two panes, dragged as far left as leaves the left
// one its floor: from 212 to 226, under an open rail.
fn with_a_gap_by_the_rail() -> Slide {
    let mut slide = Slide::new();
    slide.run(Action::SplitRight);
    let _to_the_gap = slide.point(Point::new(524.0, 300.0));
    assert!(!slide.give(LEFT_PRESS));
    assert!(slide.point(Point::new(60.0, 300.0)));
    slide
}

#[test]
fn a_gap_dragged_across_the_rail_does_not_open_it_until_it_is_let_go_there() {
    let mut slide = with_a_gap_by_the_rail();
    let _onto_the_rail = slide.point(ON_THE_RAIL);
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
    assert_eq!(slide.router.next_wake(slide.now), None);
    assert!(slide.give(LEFT_RELEASE));
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
}

#[test]
fn a_gap_under_an_open_rail_shows_no_arrows() {
    let mut slide = with_a_gap_by_the_rail();
    let _let_go = slide.give(LEFT_RELEASE);
    let on_the_gap = Point::new(218.0, 300.0);
    let _off_the_rail = slide.point(FAR_FROM_IT);
    slide.settle();
    let _to_the_gap = slide.point(on_the_gap);
    assert_eq!(slide.shape(), PointerShape::SplitAcross);
    let _open = slide.point(ON_THE_RAIL);
    slide.settle();
    let _over_the_gap = slide.point(on_the_gap);
    assert_eq!(slide.shape(), PointerShape::Arrow);
}

#[test]
fn its_field_s_keys_hold_it_open_with_the_pointer_gone_until_they_leave() {
    let mut slide = Slide::open();
    let _to_the_field = slide.point(ON_THE_FIELD);
    assert!(slide.give(LEFT_PRESS));
    let _gone = slide.point(FAR_FROM_IT);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    assert!(slide.give(Input::Key(typed("a"))));
    assert_eq!(slide.router.sidebar().search().text(), "a");
    assert!(slide.router.caret_area(handed(slide.now)).is_some());
    assert!(slide.give(Input::Key(named(NamedKey::Escape))));
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
}

// The button for the rest, over the end of the first row of an open rail.
const ON_THE_FIRST_MORE: Point = Point::new(190.0, 88.0);

fn has_a_tab_s_menu(slide: &Slide) -> bool {
    let list = slide.router.draw_list(handed(slide.now));
    list.texts().any(|text| text.content == "Close tab")
}

#[test]
fn a_tab_s_menu_holds_it_open_with_the_pointer_gone_until_the_menu_closes() {
    let mut slide = Slide::open();
    let _to_its_button = slide.point(ON_THE_FIRST_MORE);
    assert!(slide.give(LEFT_PRESS));
    let _let_go = slide.give(LEFT_RELEASE);
    assert!(has_a_tab_s_menu(&slide));
    let _gone = slide.point(FAR_FROM_IT);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL), "its row is still under it");
    assert!(slide.give(Input::Key(named(NamedKey::Escape))));
    assert!(!has_a_tab_s_menu(&slide));
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
}

#[test]
fn a_press_off_a_tab_s_menu_closes_it_and_the_rail_with_it() {
    let mut slide = Slide::open();
    let _to_its_row = slide.point(ON_THE_FIRST_SLOT);
    assert!(slide.give(RIGHT_PRESS));
    assert!(has_a_tab_s_menu(&slide));
    let _gone = slide.point(FAR_FROM_IT);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    assert!(slide.give(LEFT_PRESS));
    let _let_go = slide.give(LEFT_RELEASE);
    assert!(!has_a_tab_s_menu(&slide));
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
    assert_eq!(slide.shells.told(), [], "and no shell is told a size");
}

#[test]
fn a_press_in_a_pane_takes_the_keys_and_closes_it() {
    let mut slide = Slide::open();
    let _to_the_field = slide.point(ON_THE_FIELD);
    assert!(slide.give(LEFT_PRESS));
    let _to_the_pane = slide.point(FAR_FROM_IT);
    assert!(slide.give(LEFT_PRESS));
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
    assert!(!slide.router.sidebar().has_keys());
}

#[test]
fn the_window_losing_the_keyboard_leaves_an_open_rail_as_it_is() {
    let mut slide = Slide::open();
    let _lost = slide.give(Input::FocusLost);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL), "the pointer is still on it");
    let _gone = slide.give(Input::PointerLeft);
    slide.settle();
    assert!(slide.is_as_wide_as(RAIL));
}

#[test]
fn hidden_by_its_key_on_the_way_it_is_gone_at_once_and_comes_back_from_closed() {
    let mut slide = Slide::new();
    let _set_off = slide.point(ON_THE_RAIL);
    slide.now += TRAVEL / 2;
    slide.run(Action::ToggleSidebar);
    assert!(slide.is_as_wide_as(0.0));
    assert_eq!(slide.router.next_wake(slide.now), None);
    slide.run(Action::ToggleSidebar);
    assert!(
        slide.is_as_wide_as(RAIL),
        "closed, and opening under the pointer"
    );
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    let _gone = slide.point(FAR_FROM_IT);
    slide.run(Action::ToggleSidebar);
    slide.run(Action::ToggleSidebar);
    assert_eq!(slide.router.next_wake(slide.now), None, "not pointed at");
    assert!(slide.is_as_wide_as(RAIL));
}

#[test]
fn the_rail_s_key_makes_an_open_rail_the_full_panel_and_the_panes_give_it_room() {
    let mut slide = Slide::open();
    let pane = every_pane(&slide.router)[0];
    slide.run(Action::SidebarRail);
    assert!(slide.is_as_wide_as(FULL));
    assert_eq!(slide.router.next_wake(slide.now), None);
    let told = slide.shells.told();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, pane);
    assert_eq!(told[0].1.grid.columns, 96);
    // Back, with the pointer where the rail is.
    slide.run(Action::SidebarRail);
    assert!(slide.is_as_wide_as(RAIL));
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    assert_eq!(slide.shells.told().len(), 1, "told once, for the rail");
}

#[test]
fn a_pointer_that_outruns_the_opening_rail_keeps_it_opening() {
    let mut slide = Slide::new();
    let _set_off = slide.point(ON_THE_RAIL);
    slide.now += FRAME;
    assert!(slide.width() < 100.0);
    let _ahead = slide.point(OVER_THE_PANE);
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
}

#[test]
fn with_animate_off_it_is_open_or_closed_at_once() {
    let mut slide = Slide::with(Sidebar {
        animate: false,
        ..as_a_rail()
    });
    assert!(slide.point(ON_THE_RAIL));
    assert!(slide.is_as_wide_as(FULL));
    assert_eq!(slide.router.next_wake(slide.now), None);
    assert!(slide.point(FAR_FROM_IT));
    assert!(slide.is_as_wide_as(RAIL));
    assert_eq!(slide.router.next_wake(slide.now), None);
}

// A split refused on the way open: the rail's next frame comes
// first, and once it rests the notice's end is what is waited for.
#[test]
fn the_next_waking_is_the_sooner_of_the_rail_s_frame_and_a_notice_s_end() {
    let mut slide = Slide::new();
    for _ in 0..3_u8 {
        slide.run(Action::SplitRight);
    }
    let said = slide.now;
    assert_eq!(
        slide.router.next_wake(said),
        Some(said + flux_notices::SHOWN_FOR)
    );
    let _set_off = slide.point(ON_THE_RAIL);
    assert_eq!(slide.router.next_wake(said), Some(said + FRAME));
    slide.settle();
    assert_eq!(
        slide.router.next_wake(slide.now),
        Some(said + flux_notices::SHOWN_FOR)
    );
}

#[test]
fn the_engine_asks_for_a_frame_each_time_it_moves_and_none_once_it_rests() {
    let keymap = flux_keys::Keymap::defaults();
    let mut running = running_on(flux_with(WINDOW, keymap, as_a_rail()));
    let t0 = running.clock.get();
    assert_eq!(running.engine.before_sleep(), None);
    running.engine.input(Input::PointerMoved(ON_THE_RAIL));
    let mut frames = running.window.redraws_asked.get();
    while let Some(next) = running.engine.before_sleep() {
        assert_eq!(
            running.engine.before_sleep(),
            Some(next),
            "asked again at the same moment"
        );
        assert_eq!(running.window.redraws_asked.get(), frames, "once a frame");
        running.clock.set(next);
        frames += 1;
    }
    assert_eq!(running.window.redraws_asked.get(), frames, "where it rests");
    assert_eq!(running.clock.get(), t0 + TRAVEL);
    for later in [FRAME, TRAVEL, Duration::from_secs(60)] {
        running.clock.set(t0 + TRAVEL + later);
        assert_eq!(running.engine.before_sleep(), None);
    }
    assert_eq!(running.window.redraws_asked.get(), frames);
}

// A press where the search field is coming gives it the keys before
// there is a caret to draw, and no input comes to say that there is.
#[test]
fn the_window_is_told_where_the_caret_is_once_the_rail_has_slid_to_it() {
    let keymap = flux_keys::Keymap::defaults();
    let mut running = running_on(flux_with(WINDOW, keymap, as_a_rail()));
    running.engine.input(Input::PointerMoved(ON_THE_RAIL));
    running.engine.input(Input::PointerMoved(ON_THE_FIELD));
    running.engine.input(LEFT_PRESS);
    assert!(running.window.caret_areas.borrow().is_empty());
    running.clock.set(running.clock.get() + TRAVEL);
    assert_eq!(running.engine.before_sleep(), None);
    assert_eq!(running.window.caret_areas.borrow().len(), 1);
}

#[test]
fn the_rail_s_key_with_the_pointer_where_the_rail_comes_opens_it() {
    let mut slide = Slide::with(Config::default().sidebar);
    let _on_the_panel = slide.point(ON_THE_RAIL);
    let chord = chord_of(Action::SidebarRail);
    let _held = slide.give(Input::Modifiers(chord.modifiers));
    assert!(slide.give(key_of(chord)));
    assert!(slide.is_as_wide_as(RAIL));
    slide.settle();
    assert!(slide.is_as_wide_as(FULL));
    assert_eq!(slide.router.caret_area(any_moment()), None);
}
