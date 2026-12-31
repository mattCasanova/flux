// The bar along the foot of a tab's row: how far a program there says its
// work has got, and the frames owed while one slides. And its line of what
// it is doing, on the row's card.

use std::time::{Duration, Instant};

use flux_color::Color;
use flux_engine::Router;
use flux_input::Input;
use flux_keys::Action;
use flux_math::Rect;

use crate::drive::{Drive as _, ON_THE_FIRST_ROW, every_pane, handed};
use crate::tab_rows::{SECOND, an_agent_runs, ends, on_main, reports, starts};

const FRAME: Duration = Duration::from_millis(33);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hue {
    Running,
    Bell,
    Failed,
}

// A row's bar as it is drawn: how wide it is filled, of the 198 points
// it has in a sidebar of the width these tests have, and in which color.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    Filled(f32, Hue),
    Slides,
}

// Told by where each thing is: a bar is 2 points thick between its row's
// paddings, on a faint line of the same color, and one that slides has a
// round head 4 points across.
fn bars_at(router: &Router, now: Instant) -> Vec<Bar> {
    let list = router.draw_list(handed(now));
    let ui = &router.theme().ui;
    let hue = |color: Color| {
        let solid = color.with_alpha(1.0);
        [
            (ui.sidebar_running, Hue::Running),
            (ui.sidebar_bell, Hue::Bell),
            (ui.sidebar_failed, Hue::Failed),
        ]
        .into_iter()
        .find_map(|(of, hue)| (of.with_alpha(1.0) == solid).then_some(hue))
    };
    let on_a_row = |rect: &Rect| (rect.origin.x - 16.0).abs() < f32::EPSILON;
    let mut bars = Vec::new();
    for (rect, color) in list.rects() {
        let (tall, faint) = (rect.size.height, color.a < 0.5);
        match hue(color) {
            Some(hue) if on_a_row(&rect) && (tall - 2.0).abs() < 1e-3 && faint => {
                bars.push(Bar::Filled(0.0, hue));
            }
            Some(_) if on_a_row(&rect) && (tall - 2.0).abs() < 1e-3 => {
                if let Some(Bar::Filled(wide, _)) = bars.last_mut() {
                    *wide = rect.size.width;
                }
            }
            Some(Hue::Running) if (tall - 4.0).abs() < 1e-3 && rect.origin.x < 230.0 => {
                bars.push(Bar::Slides);
            }
            _ => {}
        }
    }
    bars
}

fn bars(router: &Router) -> Vec<Bar> {
    bars_at(router, Instant::now())
}

fn told(body: &str) -> String {
    format!("\x1b]9;4;{body}\x1b\\")
}

// Matt, 2026-12-31: filled where a program sends a real percent, and the
// bar that slides for any other command at work, as in the old Flux.
#[test]
fn a_command_at_work_has_the_bar_that_slides_and_one_that_says_how_far_it_has_got_that() {
    let (mut panes, pane) = on_main();
    assert_eq!(bars(&panes.router), [], "at a prompt");
    assert!(panes.wrote(pane, &starts("sleep 5")));
    assert_eq!(bars(&panes.router), [Bar::Slides], "it has said nothing");
    for (body, bar) in [
        ("1;50", Bar::Filled(99.0, Hue::Running)),
        ("2;50", Bar::Filled(99.0, Hue::Failed)),
        ("4;100", Bar::Filled(198.0, Hue::Bell)),
        ("2", Bar::Filled(198.0, Hue::Failed)),
        ("1;0", Bar::Filled(0.0, Hue::Running)),
        ("3", Bar::Slides),
        ("1;50", Bar::Filled(99.0, Hue::Running)),
        ("0", Bar::Slides),
    ] {
        assert!(panes.wrote(pane, &told(body)), "{body:?} is drawn");
        assert_eq!(bars(&panes.router), [bar], "{body:?}");
    }
    let _half = panes.wrote(pane, &told("1;50"));
    let _ended = panes.wrote(pane, &ends(0));
    assert_eq!(bars(&panes.router), [], "its command has ended");
    let _next = panes.wrote(pane, &starts("make"));
    assert_eq!(
        bars(&panes.router),
        [Bar::Slides],
        "the next has said nothing"
    );
}

// A program that says what it is doing is taken at its word: at rest, or
// stopped for the person, nothing slides.
#[test]
fn a_program_that_says_it_is_at_rest_or_needs_the_person_has_no_bar_that_slides() {
    let (mut panes, pane, _) = an_agent_runs();
    assert_eq!(bars(&panes.router), [Bar::Slides]);
    assert!(panes.wrote(pane, &reports("blocked")));
    assert_eq!(bars(&panes.router), []);
    assert!(panes.wrote(pane, &reports("working")));
    assert_eq!(bars(&panes.router), [Bar::Slides]);
    let half = "\x1b]7501;state=working:progress=50\x1b\\";
    assert!(panes.wrote(pane, half));
    assert_eq!(bars(&panes.router), [Bar::Filled(99.0, Hue::Running)]);
    for at_rest in ["done", "error", "idle"] {
        assert!(panes.wrote(pane, &reports(at_rest)), "{at_rest}");
        assert_eq!(bars(&panes.router), [], "{at_rest}");
    }
}

// The old Flux's guess: one that reads keys and has gone quiet waits for
// the person, and is not at work.
#[test]
fn a_command_that_waits_for_the_person_has_no_bar_until_it_writes_again() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert_eq!(bars(&panes.router), [Bar::Slides]);
    for later in 1..5 {
        let _looked = panes.router.tick(t0 + SECOND * later);
    }
    assert_eq!(bars(&panes.router), [], "quiet for three seconds");
    assert!(
        !panes.router.tick(t0 + SECOND * 4 + FRAME),
        "and no frame is owed"
    );
    panes.feed(pane, "on it");
    let _looked = panes.router.tick(t0 + SECOND * 5);
    assert_eq!(bars(&panes.router), [Bar::Slides]);
}

#[test]
fn a_tab_behind_has_its_bar_and_a_tab_shows_the_strongest_of_its_panes() {
    let (mut panes, pane) = on_main();
    assert!(panes.wrote(pane, &starts("make")));
    assert!(panes.wrote(pane, &told("1;50")));
    panes.router.act(Action::SplitRight);
    let beside = every_pane(&panes.router)[1];
    assert!(panes.wrote(beside, &starts("test")));
    assert!(panes.wrote(beside, &told("4;25")));
    assert_eq!(
        bars(&panes.router),
        [Bar::Filled(50.0, Hue::Bell)],
        "paused over going"
    );
    assert!(panes.wrote(beside, &told("0")));
    assert_eq!(bars(&panes.router), [Bar::Filled(99.0, Hue::Running)]);
    panes.router.act(Action::NewTab);
    assert!(
        panes.wrote(pane, &told("1;100")),
        "a frame is asked for a row behind"
    );
    assert_eq!(bars(&panes.router), [Bar::Filled(198.0, Hue::Running)]);
}

fn owed(router: &Router, now: Instant) -> bool {
    router.next_wake(now).is_some_and(|at| at <= now + FRAME)
}

// Thirty frames a second while one slides.
#[test]
fn frames_are_owed_while_a_bar_slides_at_their_own_pace() {
    let (mut panes, pane) = on_main();
    let t0 = Instant::now();
    let _looked = panes.router.tick(t0);
    assert!(!owed(&panes.router, t0), "nothing slides at a prompt");
    assert!(panes.wrote(pane, &starts("sleep 5")));
    assert!(panes.router.tick(t0), "the first of them");
    assert!(owed(&panes.router, t0));
    assert!(!panes.router.tick(t0 + FRAME / 2), "not between two");
    assert!(panes.router.tick(t0 + FRAME));
    assert!(owed(&panes.router, t0 + FRAME));
    // It has moved on between the two.
    let early = panes.router.draw_list(handed(t0 + SECOND / 2));
    let late = panes.router.draw_list(handed(t0 + SECOND * 3 / 4));
    assert_ne!(early, late);
}

#[test]
fn no_frame_is_owed_once_the_bar_is_filled_or_its_command_has_ended() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert!(panes.router.tick(t0) && owed(&panes.router, t0));
    assert!(panes.wrote(pane, &told("1;50")));
    let filled = t0 + FRAME;
    assert!(!panes.router.tick(filled), "one that is filled keeps still");
    assert!(!owed(&panes.router, filled));
    assert!(panes.wrote(pane, &told("3")));
    assert!(panes.router.tick(filled) && owed(&panes.router, filled));
    let _ended = panes.wrote(pane, &ends(0));
    // Something else may be owed a wake then, and no frame comes of it.
    for frames in 1..4 {
        assert!(!panes.router.tick(filled + FRAME * frames), "{frames}");
    }
}

#[test]
fn no_frame_is_owed_for_a_bar_in_a_sidebar_that_is_hidden() {
    let (mut panes, _, t0) = an_agent_runs();
    assert!(panes.router.tick(t0));
    panes.router.act(Action::ToggleSidebar);
    assert!(!panes.router.tick(t0 + FRAME));
    let next = panes.router.next_wake(t0 + FRAME);
    assert!(next.is_none_or(|at| at > t0 + FRAME * 2), "{next:?}");
    panes.router.act(Action::ToggleSidebar);
    assert!(panes.router.tick(t0 + FRAME * 2));
}

// Covered whole, in the Dock or on another desktop: nobody sees it slide.
#[test]
fn no_frame_is_owed_for_a_bar_in_a_window_none_of_which_can_be_seen() {
    let (mut panes, _, t0) = an_agent_runs();
    assert!(panes.router.tick(t0));
    let _hidden = panes.router.given(Input::Hidden);
    assert!(!panes.router.tick(t0 + FRAME));
    let next = panes.router.next_wake(t0 + FRAME);
    assert!(next.is_none_or(|at| at > t0 + FRAME * 2), "{next:?}");
    assert!(panes.router.given(Input::Shown), "it is drawn again");
    assert!(panes.router.tick(t0 + FRAME * 2));
}

// `cnVubmluZyB0ZXN0cw` is "running tests".
#[test]
fn the_card_of_a_tab_s_row_says_its_program_s_line_in_quotes_while_it_works() {
    let (mut panes, pane, _) = an_agent_runs();
    let _pointed = panes.router.given(Input::PointerMoved(ON_THE_FIRST_ROW));
    let quoted = |router: &Router| -> Vec<String> {
        let list = router.drawn();
        let said = list
            .texts()
            .filter(|text| text.content.starts_with('\u{201c}'));
        said.map(|text| text.content.clone()).collect()
    };
    assert_eq!(quoted(&panes.router), [""; 0]);
    let working = "\x1b]7501;state=working:msg=cnVubmluZyB0ZXN0cw\x1b\\";
    assert!(panes.wrote(pane, working));
    assert_eq!(quoted(&panes.router), ["\u{201c}running tests\u{201d}"]);
    assert!(panes.wrote(pane, &reports("done")));
    assert_eq!(quoted(&panes.router), [""; 0], "at rest it is over");
}
