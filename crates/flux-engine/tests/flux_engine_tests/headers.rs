// The time of a command that runs, in its header.

use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_config::Config;
use flux_engine::{News, Router};
use flux_input::{Input, Wheel};
use flux_keys::{Action, Keymap};
use flux_marks::Nonce;
use flux_math::Point;
use flux_mux::PaneId;
use flux_window::App as _;

use crate::drive::{WINDOW, any_moment, every_pane, handed, start_with};
use crate::engine::running_on;
use crate::fakes::{Desk, DeskShells};

const ON_THE_PANE: Point = Point::new(600.0, 300.0);
const SECOND: Duration = Duration::from_secs(1);
const BOX_DIMS: Duration = Duration::from_millis(150);

pub(crate) fn nonce() -> Nonce {
    Nonce::new([0x5e; 16])
}

fn mark(before: &str) -> String {
    mark_saying(before, "")
}

pub(crate) fn mark_saying(before: &str, after: &str) -> String {
    let so_far = format!("133;{before};flux={};{after}", nonce().as_text());
    format!("\x1b]{so_far}{}\x1b\\", so_far.len())
}

// A command at a prompt, and so many rows of what it prints.
fn started(rows: usize) -> String {
    let printed = "x\r\n".repeat(rows);
    [&mark("A"), &mark("B"), "serve\r\n", &mark("C"), &printed].concat()
}

fn ended() -> String {
    [mark("D;0"), mark("A"), mark("B")].concat()
}

struct OnePane {
    router: Router,
    desk: Rc<Desk>,
    id: PaneId,
}

impl OnePane {
    fn new() -> Self {
        let (shells, desk) = DeskShells::signed(Some(nonce()));
        // The sidebar is not to move: the bar that slides on the row of a
        // tab whose command runs owes frames of its own (`tab_bars.rs`),
        // and these are of the time in a header alone.
        let sidebar = flux_config::Sidebar {
            animate: false,
            ..Config::default().sidebar
        };
        let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
        let router = Router::new(start, any_moment());
        let id = every_pane(&router)[0];
        Self { router, desk, id }
    }

    fn writes(&mut self, bytes: &str, at: Instant) {
        self.desk.feed(self.id, bytes.as_bytes());
        assert!(self.router.hear(News::Shell(self.id), handed(at)));
    }

    fn scrolls(&mut self, notches: f32, at: Instant) {
        for input in [
            Input::PointerMoved(ON_THE_PANE),
            Input::Wheel(Wheel::Lines { x: 0.0, y: notches }),
        ] {
            let _drawn = self.router.input(input, handed(at));
        }
    }

    // The times in the headers drawn at a moment, each out of its brackets.
    fn times(&self, at: Instant) -> Vec<String> {
        let list = self.router.draw_list(handed(at));
        list.texts()
            .filter_map(|text| text.content.strip_prefix('(')?.strip_suffix(')'))
            .filter(|time| time.ends_with('s') && time.starts_with(|c: char| c.is_ascii_digit()))
            .map(str::to_owned)
            .collect()
    }
}

#[test]
fn the_time_of_a_command_that_runs_is_drawn_again_at_each_whole_second_and_not_between() {
    let t0 = Instant::now();
    let mut pane = OnePane::new();
    pane.writes(&started(2), t0);
    assert_eq!(pane.times(t0), [""; 0], "its first second says nothing");
    assert_eq!(pane.router.next_wake(t0), Some(t0 + BOX_DIMS));
    assert!(pane.router.tick(t0 + BOX_DIMS), "its box has no keys");
    assert_eq!(pane.router.next_wake(t0), Some(t0 + SECOND));
    assert!(!pane.router.tick(t0 + SECOND / 2));
    assert!(pane.router.tick(t0 + SECOND));
    assert!(!pane.router.tick(t0 + SECOND), "once");
    assert_eq!(pane.times(t0 + SECOND), ["1s"]);
    // Asked late, it keeps to the whole seconds since the start.
    let late = t0 + SECOND * 72 + SECOND / 3;
    assert!(pane.router.tick(late));
    assert_eq!(pane.times(late), ["1m 12s"]);
    assert_eq!(pane.router.next_wake(late), Some(t0 + SECOND * 73));

    pane.writes(&ended(), late);
    let asks = late + Duration::from_millis(50);
    assert_eq!(pane.router.next_wake(late), Some(asks), "nothing runs");
    assert!(!pane.router.tick(late + SECOND * 5));
    assert_eq!(pane.router.next_wake(late), None);
}

// All of it comes at once, so no frame ever showed its own header: the
// one stuck at the pane's top says its time.
#[test]
fn a_command_whose_header_has_left_the_top_is_timed_in_the_one_stuck_there() {
    let t0 = Instant::now();
    let mut pane = OnePane::new();
    pane.writes(&started(100), t0);
    assert!(pane.router.next_wake(t0).is_some());
    let later = t0 + SECOND * 10;
    assert!(pane.router.tick(later));
    assert_eq!(pane.times(later), ["10s"]);
    pane.scrolls(500.0, later);
    assert_eq!(pane.times(later), ["10s"], "its own, and none is stuck");
    pane.scrolls(-500.0, later);
    assert_eq!(pane.times(later), ["10s"]);
    assert_eq!(pane.router.next_wake(later), Some(later + SECOND));
}

#[test]
fn a_pane_behind_draws_no_time_and_one_shown_again_has_its_own() {
    let t0 = Instant::now();
    let mut pane = OnePane::new();
    pane.writes(&started(2), t0);
    pane.router.run(Action::NewTab, handed(t0));
    // Its command is still looked at, for its tab's row: no time is drawn.
    assert_eq!(pane.router.next_wake(t0), Some(t0 + SECOND));
    let later = t0 + SECOND * 5;
    assert!(!pane.router.tick(later));
    pane.router.run(Action::PrevTab, handed(later));
    assert_eq!(pane.times(later), ["5s"]);
}

// Its shell wakes the engine for it, though nobody sees the pane, and
// the tab's row says it runs.
#[test]
fn a_command_begun_in_a_pane_behind_is_timed_from_its_news() {
    let t0 = Instant::now();
    let mut pane = OnePane::new();
    pane.router.run(Action::NewTab, handed(t0));
    pane.desk.feed(pane.id, started(2).as_bytes());
    assert!(pane.router.hear(News::Shell(pane.id), handed(t0)));
    let later = t0 + SECOND * 5;
    assert!(!pane.router.tick(later), "a row has no time in it");
    pane.router.run(Action::PrevTab, handed(later));
    assert_eq!(pane.times(later), ["5s"]);
}

#[test]
fn two_panes_commands_are_each_timed_from_their_own_start() {
    let t0 = Instant::now();
    let mut left = OnePane::new();
    left.router.run(Action::SplitRight, handed(t0));
    let right = every_pane(&left.router)[1];
    left.writes(&started(2), t0);
    let half_past = t0 + SECOND * 10 + SECOND / 2;
    left.desk.feed(right, started(2).as_bytes());
    assert!(left.router.hear(News::Shell(right), handed(half_past)));
    assert_eq!(left.times(half_past), ["10s"], "its first second");

    let both = t0 + SECOND * 13;
    assert!(left.router.tick(both));
    assert_eq!(left.times(both), ["13s", "2s"]);
    // Each is due at its own whole second.
    let rights = half_past + SECOND * 3;
    assert_eq!(left.router.next_wake(both), Some(rights));
    assert!(left.router.tick(rights));
    assert_eq!(left.times(rights), ["13s", "3s"]);
    assert_eq!(left.router.next_wake(rights), Some(t0 + SECOND * 14));

    left.writes(&ended(), rights);
    assert_eq!(left.times(rights), ["3s"], "the other's is as it was");
}

// Between two takes one ends and another starts.
#[test]
fn another_command_is_timed_from_when_it_was_seen() {
    let t0 = Instant::now();
    let mut pane = OnePane::new();
    pane.writes(&started(1), t0);
    let later = t0 + SECOND * 30;
    pane.writes(&[mark("D;0"), started(1)].concat(), later);
    assert_eq!(pane.times(later + SECOND * 2), ["2s"]);
}

#[test]
fn the_engine_is_woken_once_a_second_for_one_frame_while_a_command_runs() {
    let mut pane = OnePane::new();
    pane.writes(&started(2), Instant::now());
    let mut running = running_on(pane.router);
    let mut frames = running.window.redraws_asked.get();
    let dims = running.engine.before_sleep().expect("a box is in view");
    running.clock.set(dims);
    frames += 1;
    let mut next = running.engine.before_sleep().expect("a time is in view");
    for _ in 0..3_u8 {
        running.clock.set(next);
        frames += 1;
        let after = running.engine.before_sleep();
        assert_eq!(after, Some(next + SECOND));
        assert_eq!(running.engine.before_sleep(), after);
        assert_eq!(running.window.redraws_asked.get(), frames);
        next += SECOND;
    }
}
