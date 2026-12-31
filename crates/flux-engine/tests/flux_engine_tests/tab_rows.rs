// What each tab's row says of its shells, and when a frame is asked for
// it.

use std::slice;
use std::time::{Duration, Instant};

use flux_drawlist::{DrawList, Icon};
use flux_engine::{News, Router};
use flux_input::Input;
use flux_keys::Action;
use flux_math::Rect;
use flux_mux::PaneId;
use flux_testlog::logged_by;
use flux_testscene::typed;
use flux_theme::Theme;
use flux_views::Dot;
use flux_window::App as _;

use crate::branches::{Panes, in_folder, prompt};
use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, ON_THE_FIRST_ROW, any_moment, click, every_pane, press,
};
use crate::engine::running_on;
use crate::headers::mark_saying;

// A row as it is drawn: its tab's name, the line under it and its dot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowDrawn {
    pub(crate) name: String,
    pub(crate) under: String,
    pub(crate) dot: Option<Dot>,
}

fn row(name: &str, under: &str, dot: Option<Dot>) -> RowDrawn {
    RowDrawn {
        name: name.to_owned(),
        under: under.to_owned(),
        dot,
    }
}

// Told by where each thing is: a row is 44 points about its icon, its
// words start 42 points across and end with the sidebar, and its dot is at
// the icon's corner. A branch is drawn after its icon, apart from what is
// before it on its line.
pub(crate) fn rows_drawn(list: &DrawList, theme: &Theme) -> Vec<RowDrawn> {
    let ui = &theme.ui;
    let sidebar = list.rects().find(|&(_, color)| color == ui.tab_bg);
    let across = 42.0..sidebar.map_or(0.0, |(rect, _)| rect.right());
    let of = |icon: Rect| {
        let down = icon.origin.y - 14.0..icon.origin.y + 30.0;
        let words = |size: f32| -> String {
            list.texts()
                .filter(|text| down.contains(&text.origin.y))
                .filter(|text| across.contains(&text.origin.x))
                .filter(|text| (text.font.size - size).abs() < f32::EPSILON)
                .map(|text| text.content.as_str())
                .collect()
        };
        let at = Rect::new(27.0, icon.bottom() - 5.0, 8.0, 8.0);
        let color = list.rects().find(|(rect, _)| *rect == at);
        // One that waits is hollow: its row's own color is inside it.
        let inside = Rect::new(28.5, icon.bottom() - 3.5, 5.0, 5.0);
        let is_hollow = list.rects().any(|(rect, _)| rect == inside);
        let dot = color.map(|(_, color)| match color {
            color if color == ui.sidebar_running && is_hollow => Dot::Waiting,
            color if color == ui.sidebar_running => Dot::Running,
            color if color == ui.sidebar_finished => Dot::Finished,
            color if color == ui.sidebar_failed => Dot::Failed,
            color if color == ui.sidebar_bell => Dot::Bell,
            color if color == ui.sidebar_blocked => Dot::NeedsYou,
            other => panic!("a dot of {other:?}"),
        });
        RowDrawn {
            name: words(13.0),
            under: words(11.5),
            dot,
        }
    };
    // The card of the row under the pointer has such an icon too, beside
    // the sidebar.
    list.icons()
        .filter(|(icon, place, _)| *icon == Icon::SquareTerminal && place.origin.x < 42.0)
        .map(|(_, icon, _)| of(icon))
        .collect()
}

fn rows(router: &Router) -> Vec<RowDrawn> {
    rows_drawn(&router.drawn(), router.theme())
}

fn dots(router: &Router) -> Vec<Option<Dot>> {
    rows(router).into_iter().map(|row| row.dot).collect()
}

pub(crate) fn starts(line: &str) -> String {
    let escaped = line.replace(' ', "%20").replace('\n', "%0A");
    mark_saying("C", &format!("line={escaped};"))
}

pub(crate) fn ends(code: u8) -> String {
    [mark_saying(&format!("D;{code}"), ""), prompt()].concat()
}

// The first tab's one pane, at a prompt in `/repo` on `main`.
pub(crate) fn on_main() -> (Panes, PaneId) {
    let mut panes = Panes::new();
    let pane = every_pane(&panes.router)[0];
    let asked = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(panes.answered(&asked, Some("main")));
    (panes, pane)
}

// The same, with a tab opened in front of it.
fn on_main_behind() -> (Panes, PaneId) {
    let (mut panes, pane) = on_main();
    panes.router.act(Action::NewTab);
    (panes, pane)
}

#[test]
fn the_row_in_front_says_the_branch_at_a_prompt_and_what_runs_before_it_with_a_dot() {
    let (mut panes, pane) = on_main();
    assert_eq!(rows(&panes.router), [row("repo", "main", None)]);
    assert!(panes.wrote(pane, &starts("cargo build")));
    let running = row("repo", "cargo build \u{b7} main", Some(Dot::Running));
    assert_eq!(rows(&panes.router), [running]);
    for code in [0, 1] {
        let asked = panes.asked_by(pane, &ends(code));
        assert!(!panes.answered(&asked, Some("main")), "as was guessed");
        let at_a_prompt = [row("repo", "main", None)];
        assert_eq!(rows(&panes.router), at_a_prompt, "it was seen to end");
        assert!(panes.wrote(pane, &starts("x")));
    }
}

pub(crate) const SECOND: Duration = Duration::from_secs(1);

// The first tab's pane with a command that runs and reads keys as they are
// pressed, as an agent does, and the moment it was seen to start.
pub(crate) fn an_agent_runs() -> (Panes, PaneId, Instant) {
    let (mut panes, pane) = on_main();
    assert!(panes.wrote(pane, &starts("agent")));
    panes.reads_keys(pane, true);
    (panes, pane, Instant::now())
}

// The old Flux's guess: quiet for three seconds while it reads keys. The
// engine looks each second, so a look is where it is seen.
#[test]
fn a_command_that_reads_keys_and_has_gone_quiet_waits_and_is_at_work_when_it_writes_again() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert_eq!(dots(&panes.router), [Some(Dot::Running)]);
    assert!(panes.router.next_wake(t0) <= Some(t0 + SECOND));
    assert!(panes.router.tick(t0 + SECOND), "it has written nothing");
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting)]);

    panes.feed(pane, "thinking");
    assert!(panes.router.tick(t0 + SECOND * 2));
    assert_eq!(dots(&panes.router), [Some(Dot::Running)]);
    // A tick may draw the time its command has run anew, so the dot is
    // what is read.
    for quiet in [3, 4] {
        let _timed = panes.router.tick(t0 + SECOND * quiet);
        assert_eq!(dots(&panes.router), [Some(Dot::Running)], "{quiet}");
    }
    assert!(panes.router.tick(t0 + SECOND * 5), "three seconds quiet");
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting)]);
    let _timed = panes.router.tick(t0 + SECOND * 60);
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting)], "and waits on");
}

#[test]
fn a_command_that_reads_no_keys_is_at_work_however_quiet_it_is() {
    let (mut panes, pane, t0) = an_agent_runs();
    panes.reads_keys(pane, false);
    let _timed = panes.router.tick(t0 + SECOND * 60);
    assert_eq!(dots(&panes.router), [Some(Dot::Running)]);
}

// Nobody is told of what a pane behind writes: the look alone finds it.
#[test]
fn the_row_of_a_tab_behind_says_its_command_waits_and_then_that_it_is_at_work() {
    let (mut panes, pane, t0) = an_agent_runs();
    panes.router.act(Action::NewTab);
    assert!(panes.router.tick(t0 + SECOND));
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting), None]);
    panes.feed(pane, "at work");
    assert!(panes.router.tick(t0 + SECOND * 2));
    assert_eq!(dots(&panes.router), [Some(Dot::Running), None]);
}

// A key typed at a program that waits is answered with its echo, which is
// no work. One at work stays at work.
#[test]
fn what_a_command_that_waits_writes_as_it_is_typed_at_leaves_it_waiting() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert!(panes.router.tick(t0 + SECOND));
    let _sent = panes.router.given(Input::Key(typed("y")));
    panes.feed(pane, "y");
    let _timed = panes.router.tick(t0 + SECOND * 2);
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting)]);
    panes.feed(pane, "on it");
    assert!(panes.router.tick(t0 + SECOND * 3));
    assert_eq!(dots(&panes.router), [Some(Dot::Running)]);
}

#[test]
fn a_command_that_ended_is_looked_at_no_more_and_the_next_is_watched_from_its_start() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert!(panes.router.tick(t0 + SECOND));
    let _drawn = panes.wrote(pane, &ends(0));
    assert_eq!(dots(&panes.router), [None]);
    assert!(!panes.router.tick(t0 + SECOND * 10));
    panes.reads_keys(pane, false);
    assert!(panes.wrote(pane, &starts("make")));
    assert_eq!(dots(&panes.router), [Some(Dot::Running)], "not as the last");
}

pub(crate) fn reports(state: &str) -> String {
    format!("\x1b]7501;state={state}:app=agent\x1b\\")
}

// A program that says what it is doing is taken at its word, however
// quiet it is and whatever it reads: the guess is for the others.
#[test]
fn a_program_that_says_it_has_stopped_for_the_person_needs_you_and_at_rest_has_no_dot() {
    let (mut panes, pane, t0) = an_agent_runs();
    assert!(panes.wrote(pane, &reports("working")));
    let _timed = panes.router.tick(t0 + SECOND * 60);
    assert_eq!(dots(&panes.router), [Some(Dot::Running)], "not waiting");
    assert!(panes.wrote(pane, &reports("blocked")));
    assert_eq!(dots(&panes.router), [Some(Dot::NeedsYou)]);
    for at_rest in ["idle", "done", "error"] {
        assert!(panes.wrote(pane, &reports(at_rest)), "{at_rest}");
        assert_eq!(dots(&panes.router), [None], "{at_rest}");
    }
    assert!(panes.wrote(pane, &reports("clear")));
    assert_eq!(dots(&panes.router), [Some(Dot::Running)], "the guess again");
    for later in [61, 65] {
        let _looked = panes.router.tick(t0 + SECOND * later);
    }
    assert_eq!(dots(&panes.router), [Some(Dot::Waiting)], "and quiet since");
}

// An agent done with a turn in a tab behind is noted as a command that
// ended there, until its tab is in front.
#[test]
fn a_program_behind_that_says_it_is_done_or_has_failed_is_noted_as_a_command_that_ended_so() {
    for (rest, noted) in [("done", Dot::Finished), ("error", Dot::Failed)] {
        let (mut panes, pane, _) = an_agent_runs();
        assert!(panes.wrote(pane, &reports("working")));
        panes.router.act(Action::NewTab);
        assert!(panes.wrote(pane, &reports("blocked")));
        assert_eq!(dots(&panes.router), [Some(Dot::NeedsYou), None]);
        assert!(panes.wrote(pane, &reports(rest)));
        assert_eq!(dots(&panes.router), [Some(noted), None], "{rest}");
        let _again = panes.wrote(pane, &reports(rest));
        panes.router.act(Action::PrevTab);
        assert_eq!(dots(&panes.router), [None, None], "seen");
    }
}

// The old Flux's: a bell in the tab in front was heard, and one behind is
// over a command that runs and under one that failed.
#[test]
fn a_bell_rung_behind_marks_its_tab_until_it_is_in_front_and_one_in_front_marks_nothing() {
    let (mut panes, pane) = on_main();
    let _drawn = panes.wrote(pane, "\x07");
    assert_eq!(dots(&panes.router), [None], "in front");
    panes.router.act(Action::NewTab);
    assert!(panes.wrote(pane, "\x07"));
    assert_eq!(dots(&panes.router), [Some(Dot::Bell), None]);
    assert!(panes.wrote(pane, &starts("make")));
    assert_eq!(dots(&panes.router), [Some(Dot::Bell), None], "over running");
    let _ended = panes.wrote(pane, &ends(1));
    assert_eq!(dots(&panes.router), [Some(Dot::Failed), None]);
    panes.router.act(Action::PrevTab);
    assert_eq!(dots(&panes.router), [None, None]);
}

#[test]
fn a_shell_that_sends_no_marks_has_its_folder_alone() {
    let mut panes = Panes::new();
    let pane = every_pane(&panes.router)[0];
    let _drawn = panes.wrote(pane, "make\r\n");
    assert_eq!(rows(&panes.router), [row("~", "", None)]);
}

#[test]
fn a_command_of_several_lines_is_its_first_and_one_not_said_is_a_dot() {
    let (mut panes, pane) = on_main();
    assert!(panes.wrote(pane, &starts("for x in a\ndo x\ndone")));
    assert_eq!(rows(&panes.router)[0].under, "for x in a \u{b7} main");
    for not_said in ["", "line-too-long;"] {
        assert!(panes.wrote(pane, &mark_saying("C", not_said)));
        let expected = [row("repo", "main", Some(Dot::Running))];
        assert_eq!(rows(&panes.router), expected);
    }
}

// Until a prompt is drawn there and looked up.
#[test]
fn a_branch_is_not_said_of_another_folder_than_it_is_of() {
    let (mut panes, pane) = on_main();
    let elsewhere = [starts("cd /b"), in_folder("/b")].concat();
    assert!(panes.wrote(pane, &elsewhere));
    let there = row("b", "cd /b", Some(Dot::Running));
    assert_eq!(rows(&panes.router), [there]);
    let asked = panes.asked_by(pane, &ends(0));
    assert_eq!(rows(&panes.router), [row("b", "", None)]);
    assert!(panes.answered(&asked, Some("b-main")));
    assert_eq!(rows(&panes.router), [row("b", "b-main", None)]);
}

#[test]
fn a_command_behind_runs_and_ends_with_a_dot_that_goes_as_its_tab_comes_to_the_front() {
    for (code, dot) in [(0, Dot::Finished), (3, Dot::Failed)] {
        let (mut panes, pane) = on_main_behind();
        assert!(panes.wrote(pane, &starts("make")));
        let running = row("repo", "make \u{b7} main", Some(Dot::Running));
        assert_eq!(rows(&panes.router)[0], running);
        assert!(panes.wrote(pane, &ends(code)));
        assert_eq!(rows(&panes.router)[0], row("repo", "main", Some(dot)));
        assert_eq!(rows(&panes.router)[1].dot, None);
        panes.router.act(Action::PrevTab);
        assert_eq!(dots(&panes.router), [None, None]);
        panes.router.act(Action::NextTab);
        assert_eq!(dots(&panes.router), [None, None], "it was seen");
    }
}

#[test]
fn each_way_a_tab_comes_to_the_front_clears_its_dot() {
    let by: [fn(&mut Router); 3] = [
        |router| assert!(click(router, ON_THE_FIRST_ROW)),
        |router| assert!(press(router, crate::drive::chord_of(Action::NextTab))),
        // The tab in front closes, and its neighbor is shown.
        |router| router.act(Action::CloseTab),
    ];
    for bring in by {
        let (mut panes, pane) = on_main_behind();
        assert!(panes.wrote(pane, &[starts("make"), ends(1)].concat()));
        assert_eq!(dots(&panes.router), [Some(Dot::Failed), None]);
        bring(&mut panes.router);
        assert_eq!(dots(&panes.router)[0], None);
    }
}

#[test]
fn a_command_begun_in_front_and_ended_behind_is_not_seen_yet() {
    let (mut panes, pane) = on_main();
    assert!(panes.wrote(pane, &starts("make")));
    panes.router.act(Action::NewTab);
    assert_eq!(dots(&panes.router), [Some(Dot::Running), None]);
    assert!(panes.wrote(pane, &ends(0)));
    assert_eq!(dots(&panes.router), [Some(Dot::Finished), None]);
}

fn sets(title: &str) -> String {
    format!("\x1b]0;{title}\x07")
}

#[test]
fn a_programs_title_is_its_rows_first_line_while_it_runs_in_front_and_behind() {
    let title = "Fix the parser";
    let titled = row(title, "repo \u{b7} main", Some(Dot::Running));
    let (mut front, its_pane) = on_main();
    let shells = [sets("me@here"), starts("claude")].concat();
    assert!(front.wrote(its_pane, &shells));
    let untitled = row("repo", "claude \u{b7} main", Some(Dot::Running));
    assert_eq!(rows(&front.router), slice::from_ref(&untitled));
    assert!(front.wrote(its_pane, &sets(title)));
    assert_eq!(rows(&front.router), slice::from_ref(&titled));

    let (mut panes, pane) = on_main_behind();
    assert!(panes.wrote(pane, &shells));
    assert_eq!(rows(&panes.router)[0], untitled);
    assert!(panes.wrote(pane, &sets(title)), "drawn anew behind");
    assert_eq!(rows(&panes.router)[0], titled);
    assert!(!panes.wrote(pane, &sets(title)), "and not for the same");
    assert!(panes.wrote(pane, &ends(0)));
    assert_eq!(
        rows(&panes.router)[0],
        row("repo", "main", Some(Dot::Finished))
    );
}

#[test]
fn the_title_is_that_of_the_pane_in_focus() {
    let (mut panes, left) = on_main();
    panes.router.act(Action::SplitRight);
    assert!(panes.wrote(left, &[starts("vim"), sets("notes.md")].concat()));
    assert_eq!(rows(&panes.router)[0].name, "repo");
    panes.router.act(Action::FocusPaneLeft);
    assert_eq!(rows(&panes.router)[0].name, "notes.md");
}

// All of each comes in one take, so none was seen to run.
#[test]
fn the_same_failure_twice_is_two_and_one_that_was_seen_is_not_told_again() {
    let (mut panes, pane) = on_main_behind();
    let fails = [starts("false"), ends(1)].concat();
    assert!(panes.wrote(pane, &fails));
    panes.router.act(Action::PrevTab);
    panes.router.act(Action::NextTab);
    assert!(!panes.wrote(pane, "output"), "the one it had");
    assert_eq!(dots(&panes.router), [None, None]);
    assert!(panes.wrote(pane, &fails), "another");
    assert_eq!(dots(&panes.router), [Some(Dot::Failed), None]);
}

#[test]
fn a_failure_shows_over_a_command_that_runs_and_one_that_then_went_well() {
    let (mut panes, pane) = on_main_behind();
    assert!(panes.wrote(pane, &[starts("a"), ends(1), starts("b")].concat()));
    let runs = row("repo", "b \u{b7} main", Some(Dot::Failed));
    assert_eq!(rows(&panes.router)[0], runs);
    assert!(panes.wrote(pane, &ends(0)));
    assert_eq!(dots(&panes.router)[0], Some(Dot::Failed));

    let (mut well, its_pane) = on_main_behind();
    assert!(well.wrote(its_pane, &[starts("a"), ends(0), starts("b")].concat()));
    assert_eq!(dots(&well.router)[0], Some(Dot::Running), "over a finish");
}

// `make` and then `ls`, typed ahead of what runs: both end in one take.
#[test]
fn a_failure_behind_is_not_lost_to_a_success_in_the_same_take() {
    let (mut panes, pane) = on_main_behind();
    let both = [starts("make"), ends(2), starts("ls"), ends(0)].concat();
    assert!(panes.wrote(pane, &both));
    assert_eq!(dots(&panes.router), [Some(Dot::Failed), None]);
    panes.router.act(Action::PrevTab);
    panes.router.act(Action::NextTab);
    assert!(panes.wrote(pane, &[starts("ls"), ends(0)].concat()));
    assert_eq!(
        dots(&panes.router),
        [Some(Dot::Finished), None],
        "it was seen"
    );
}

#[test]
fn a_pane_beside_the_one_in_focus_gives_the_tab_its_dot_and_not_its_words() {
    let (mut panes, left) = on_main();
    panes.router.act(Action::SplitRight);
    let right = every_pane(&panes.router)[1];
    assert!(panes.wrote(left, &starts("serve")));
    let beside = row("repo", "", Some(Dot::Running));
    assert_eq!(rows(&panes.router), [beside]);
    assert!(panes.wrote(left, &ends(1)));
    assert_eq!(dots(&panes.router), [None], "it is in front too");

    assert!(panes.wrote(left, &starts("serve")));
    panes.router.act(Action::NewTab);
    assert!(panes.wrote(right, &[starts("test"), ends(1)].concat()));
    assert_eq!(dots(&panes.router)[0], Some(Dot::Failed), "of the two");
    panes.router.act(Action::PrevTab);
    assert_eq!(dots(&panes.router)[0], Some(Dot::Running));
    panes.router.act(Action::FocusPaneLeft);
    let in_focus = row("repo", "serve \u{b7} main", Some(Dot::Running));
    assert_eq!(rows(&panes.router)[0], in_focus);
}

#[test]
fn a_pane_that_closes_takes_its_dot_with_it() {
    let (mut panes, left) = on_main();
    panes.router.act(Action::SplitRight);
    let right = every_pane(&panes.router)[1];
    assert!(panes.wrote(left, &starts("serve")));
    panes.router.act(Action::NewTab);
    assert!(panes.wrote(right, &[starts("test"), ends(1)].concat()));
    assert_eq!(dots(&panes.router)[0], Some(Dot::Failed));
    panes.end(right);
    assert!(panes.router.hear(News::Shell(right), any_moment()));
    assert_eq!(dots(&panes.router)[0], Some(Dot::Running));
}

// Its news is still on its way: the pointer over the pane beside asks the
// shell, and the row changes all the same.
#[test]
fn a_row_follows_whichever_take_finds_the_change() {
    let (mut panes, pane) = on_main();
    panes.feed(pane, &starts("make"));
    assert_eq!(dots(&panes.router), [None], "nothing is taken unasked");
    let _moved = panes.router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    let wheel = flux_input::Wheel::Lines { x: 0.0, y: 1.0 };
    assert!(panes.router.given(Input::Wheel(wheel)));
    assert_eq!(dots(&panes.router), [Some(Dot::Running)]);

    panes.router.act(Action::NewTab);
    panes.feed(pane, &ends(1));
    panes.router.act(Action::PrevTab);
    assert_eq!(dots(&panes.router)[0], None, "found as it is shown");
}

#[test]
fn a_frame_is_asked_for_when_a_row_behind_changes_and_never_for_output_there() {
    let (panes, pane) = on_main_behind();
    let (router, desk) = panes.into_parts();
    let mut running = running_on(router);
    let mut asks = |written: &str| {
        let before = running.window.redraws_asked.get();
        desk.feed(pane, written.as_bytes());
        running.messenger.tell(News::Shell(pane));
        running.engine.woken();
        running.window.redraws_asked.get() - before
    };
    for (written, frames, why) in [
        ("typed", 0, "output"),
        (&*starts("make"), 1, "a command starts"),
        ("one line\r\nand another\r\n", 0, "what it prints"),
        (&*ends(0), 1, "it ends"),
        (
            &*[starts("make"), mark_saying("D;0", "")].concat(),
            0,
            "and again, unseen yet",
        ),
        (&*in_folder("/repo"), 0, "the folder it is in"),
        (&*[in_folder("/c"), prompt()].concat(), 1, "another folder"),
        ("\r\n", 0, "output"),
    ] {
        assert_eq!(asks(written), frames, "{why}");
    }
}

#[test]
fn no_line_of_the_log_holds_a_command_or_a_title() {
    let ((), mut lines) = logged_by(|| {
        let (mut panes, pane) = on_main_behind();
        assert!(panes.wrote(pane, &[starts("SECRET"), sets("SECRET")].concat()));
        assert_eq!(rows(&panes.router)[0].name, "SECRET");
        assert!(panes.wrote(pane, &sets("")));
        assert_eq!(rows(&panes.router)[0].under, "SECRET \u{b7} main");
        assert!(panes.wrote(pane, &ends(1)));
        panes.router.act(Action::PrevTab);
        panes.router.act(Action::CloseTab);
    });
    // The library's own are held to its name elsewhere, and refused by it.
    lines.retain(|line| line.target.starts_with("flux"));
    assert!(lines.len() > 3, "{lines:?}");
    assert!(!format!("{lines:?}").contains("SECRET"), "{lines:?}");
}
