// A notice a program puts up (`OSC 9`, `OSC 777;notify`): its tab is
// marked where that is behind, and its words are said on Flux's one line.

use flux_engine::Router;
use flux_keys::Action;
use flux_mux::PaneId;
use flux_testlog::logged_by;
use flux_views::Dot;

use crate::branches::Panes;
use crate::drive::{Drive as _, every_pane};
use crate::tab_rows::{ends, on_main, rows_drawn, starts};

fn dots(router: &Router) -> Vec<Option<Dot>> {
    let rows = rows_drawn(&router.drawn(), router.theme());
    rows.into_iter().map(|row| row.dot).collect()
}

// What is said in quotes, which is a program's words wherever they are.
fn quoted(router: &Router) -> Vec<String> {
    let list = router.drawn();
    let said = list
        .texts()
        .filter(|text| text.content.contains('\u{201c}'));
    said.map(|text| text.content.clone()).collect()
}

// The first tab's pane, in `/repo`, with a tab opened in front of it.
fn behind() -> (Panes, PaneId) {
    let (mut panes, pane) = on_main();
    panes.router.act(Action::NewTab);
    (panes, pane)
}

#[test]
fn a_notice_put_up_behind_marks_its_tab_and_is_said_in_quotes_after_the_tab_s_name() {
    let (mut panes, pane) = behind();
    assert!(
        panes.wrote(pane, "\x1b]9;Build finished\x07"),
        "it is drawn"
    );
    assert_eq!(dots(&panes.router), [Some(Dot::Bell), None]);
    assert_eq!(
        quoted(&panes.router),
        ["repo: \u{201c}Build finished\u{201d}"]
    );
    assert!(panes.wrote(pane, "\x1b]777;notify;Tests;3 failed\x1b\\"));
    let titled = "repo: \u{201c}Tests: 3 failed\u{201d}";
    assert_eq!(quoted(&panes.router), [titled], "in the place of the last");
    panes.router.act(Action::PrevTab);
    assert_eq!(dots(&panes.router), [None, None], "seen");
    let _again = panes.wrote(pane, "plain text");
    assert_eq!(
        quoted(&panes.router),
        [titled],
        "said once, until its time is up"
    );
}

// iTerm's rule: the person is looking at it.
#[test]
fn a_notice_put_up_in_the_tab_in_front_marks_nothing_and_is_said_nowhere() {
    let (mut panes, pane) = on_main();
    let _drawn = panes.wrote(pane, "\x1b]9;Build finished\x07");
    assert_eq!(dots(&panes.router), [None]);
    assert_eq!(quoted(&panes.router), [""; 0]);
    panes.router.act(Action::SplitRight);
    let beside = every_pane(&panes.router)[1];
    let _beside = panes.wrote(beside, "\x1b]9;from the pane beside\x07");
    assert_eq!(quoted(&panes.router), [""; 0], "it is in view too");
    // Nor once its tab has gone behind: it was put up in view.
    panes.router.act(Action::NewTab);
    let _later = panes.wrote(pane, "plain text");
    assert_eq!(dots(&panes.router), [None, None]);
    assert_eq!(quoted(&panes.router), [""; 0]);
}

#[test]
fn a_notice_is_marked_as_a_bell_is_over_a_command_that_runs_and_under_one_that_failed() {
    let (mut panes, pane) = behind();
    assert!(panes.wrote(pane, &starts("make")));
    assert!(panes.wrote(pane, "\x1b]9;halfway\x07"));
    assert_eq!(dots(&panes.router), [Some(Dot::Bell), None]);
    let _ended = panes.wrote(pane, &ends(1));
    assert_eq!(dots(&panes.router), [Some(Dot::Failed), None]);
}

#[test]
fn one_of_conemu_s_commands_and_a_progress_report_are_no_notice() {
    let (mut panes, pane) = behind();
    let _drawn = panes.wrote(pane, "\x1b]9;9;/tmp\x07\x1b]9;4;1;50\x07");
    assert_eq!(dots(&panes.router), [None, None]);
    assert_eq!(quoted(&panes.router), [""; 0]);
}

#[test]
fn no_line_of_the_log_holds_a_notice_s_words() {
    let ((), mut lines) = logged_by(|| {
        let (mut panes, pane) = behind();
        let _said = panes.wrote(pane, "\x1b]777;notify;SECRET;SECRET\x1b\\");
        assert_eq!(quoted(&panes.router).len(), 1);
        panes.router.act(Action::PrevTab);
        let _seen = panes.wrote(pane, "\x1b]9;SECRET\x07");
        panes.router.act(Action::CloseTab);
    });
    // The library's own are held to its name elsewhere, and refused by it.
    lines.retain(|line| line.target.starts_with("flux"));
    assert!(!lines.is_empty(), "something is logged at all");
    assert!(!format!("{lines:?}").contains("SECRET"), "{lines:?}");
}
