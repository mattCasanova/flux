use flux_drawlist::{DrawList, Icon};
use flux_keys::Action;
use flux_testlog::logged;
use flux_testpty::or_skip;
use flux_testscene::default_theme;

use super::{Flux, Home, says_of};

// These are of real shells: a tab or a split whose shell cannot start is
// not opened. Where no PTY opens, as in a sandbox, a story says SKIPPED
// and passes, unless the checks require one (`flux-testpty`). The first
// pane says nothing of it on screen, so the log is read.
const NO_PTY: &str = "no PTY could be opened";

#[derive(Debug, thiserror::Error)]
#[error("no PTY opens here")]
struct NoPty;

fn started(home: &Home) -> Option<Flux> {
    let (flux, lines) = logged(|| home.start());
    let no_pty = lines.iter().any(|(_, line)| line.contains(NO_PTY));
    let shells = if no_pty { Err(NoPty) } else { Ok(()) };
    match or_skip(shells, |_| true)? {
        Ok(()) => Some(flux),
        Err(error) => panic!("{error}, and the checks require one"),
    }
}

// Which of the sidebar's rows is in front, a row a tab: each has a
// terminal's icon, and the words of the one in front are lit.
fn tabs(frame: &DrawList) -> Vec<bool> {
    let lit = default_theme().ui.tab_focused_text;
    let rows = frame
        .icons()
        .filter(|&(icon, _, _)| icon == Icon::SquareTerminal);
    rows.map(|(_, at, _)| {
        frame
            .texts()
            .any(|text| text.color == lit && (text.origin.y - at.origin.y).abs() < at.size.height)
    })
    .collect()
}

// A pane with a shell draws one grid of cells.
fn panes(frame: &DrawList) -> usize {
    frame.cell_grids().count()
}

// Three tabs, the second in front and split in two. The panes are counted
// once both shells have drawn.
fn three_tabs_the_second_split(flux: &mut Flux) {
    flux.press(Action::NewTab);
    flux.press(Action::NewTab);
    flux.press(Action::Tab2);
    flux.press(Action::SplitRight);
    flux.until("both panes of the second tab are drawn", |it| {
        panes(&it.frame()) == 2
    });
    assert_eq!(tabs(&flux.frame()), [false, true, false]);
}

// Matt, 2026-12-31: restore "is super useful to me". Tabs, their order,
// the splits and the tab in front come back, each with a new shell.
#[test]
fn flux_opens_with_the_tabs_it_closed_with() {
    let home = Home::new();
    let Some(mut flux) = started(&home) else {
        return;
    };
    assert_eq!(tabs(&flux.frame()), [true], "a first start has one tab");
    three_tabs_the_second_split(&mut flux);
    flux.quit();

    let mut again = home.start();
    again.until("both panes of the second tab are drawn again", |it| {
        panes(&it.frame()) == 2
    });
    assert_eq!(tabs(&again.frame()), [false, true, false]);
}

// `[session] restore`, turned off on the settings page: the tabs are
// kept no more from that press, and the next start has one new tab.
#[test]
fn with_restore_turned_off_on_the_settings_page_the_next_start_has_one_tab() {
    let home = Home::new();
    let Some(mut flux) = started(&home) else {
        return;
    };
    three_tabs_the_second_split(&mut flux);
    flux.press(Action::OpenSettings);
    flux.click_on("Session");
    flux.click_on("Restore tabs");
    flux.until("the settings file says the tabs are not kept", |_| {
        !home.settings().session.restore
    });
    flux.quit();

    let mut again = home.start();
    assert_eq!(tabs(&again.frame()), [true]);
}

// The first Flux keeps the session. One started beside it keeps none
// and says so, and its tabs are not the next start's.
#[test]
fn a_flux_started_beside_another_keeps_no_tabs_and_says_so() {
    let home = Home::new();
    let Some(mut first) = started(&home) else {
        return;
    };
    three_tabs_the_second_split(&mut first);

    let mut beside = home.start();
    assert!(
        says_of(&beside.frame(), "another Flux"),
        "it says whose the tabs are"
    );
    assert_eq!(
        tabs(&beside.frame()),
        [true],
        "and opens with one of its own"
    );
    beside.press(Action::NewTab);
    beside.quit();
    first.quit();

    let mut next = home.start();
    let shown = next.shown();
    assert_eq!(
        tabs(&next.frame()),
        [false, true, false],
        "the first's: {shown:?}"
    );
}
