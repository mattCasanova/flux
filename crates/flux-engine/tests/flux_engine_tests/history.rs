// The commands run before, for every pane: what is kept of what shells run,
// and the walk back through it at a pane's box, over shells whose marks the
// test writes by hand.

use std::time::{Duration, SystemTime};

use flux_clipboard::Held;
use flux_engine::{Handed, News};
use flux_history::Entry;
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::Action;
use flux_lookup::Found;
use flux_testlog::logged;
use flux_testscene::{named, typed};

use crate::box_pane::{
    ASKS_AFTER, Pane, ctrl, ends, opens, replies, runs, runs_line, takes, text_of,
};
use crate::drive::{any_moment, every_pane, handed};
use crate::headers::mark_saying;

pub(crate) fn entries(commands: &[&str]) -> Vec<Entry> {
    let entry = |command: &&str| Entry::of(command.as_bytes().to_vec(), Some(1));
    commands.iter().filter_map(entry).collect()
}

fn hears(pane: &mut Pane, found: Found) {
    let changes = pane.router.hear(News::History(found), handed(pane.now));
    assert!(!changes, "nobody is moved by it, and nothing is drawn");
}

pub(crate) fn knowing(commands: &[&str]) -> Pane {
    let mut pane = Pane::at_a_prompt();
    hears(&mut pane, Found::Before(entries(commands)));
    pane
}

fn up(pane: &mut Pane) -> String {
    pane.presses(named(NamedKey::ArrowUp), Modifiers::default());
    pane.text()
}

fn down(pane: &mut Pane) -> String {
    pane.presses(named(NamedKey::ArrowDown), Modifiers::default());
    pane.text()
}

// A command, from its start to the next prompt.
fn ran(escaped: &str) -> String {
    [runs_line(escaped), ends()].concat()
}

fn kept(pane: &Pane) -> Vec<String> {
    let kept = pane.keeper.kept();
    kept.into_iter().map(|(command, _)| command).collect()
}

#[test]
fn up_and_down_walk_the_box_through_the_history_and_send_the_shell_nothing() {
    let mut pane = knowing(&["one", "two"]);
    pane.types("dra");
    pane.presses(named(NamedKey::ArrowLeft), Modifiers::default());
    assert_eq!((up(&mut pane).as_str(), pane.caret()), ("two", Some(3)));
    assert_eq!(up(&mut pane), "one");
    assert!(!pane.presses(named(NamedKey::ArrowUp), Modifiers::default()));
    assert_eq!(pane.text(), "one", "there is none before it");
    assert_eq!(down(&mut pane), "two");
    assert_eq!((down(&mut pane).as_str(), pane.caret()), ("dra", Some(2)));
    assert!(!pane.presses(named(NamedKey::ArrowDown), Modifiers::default()));
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn an_edit_in_the_middle_makes_the_line_the_persons_own() {
    let mut pane = knowing(&["one", "two"]);
    pane.types("draft");
    up(&mut pane);
    up(&mut pane);
    pane.types("s");
    assert_eq!(down(&mut pane), "ones", "no walk is under way");
    pane.board.hold(Held::Text("!".to_owned()));
    assert_eq!(up(&mut pane), "two");
    pane.router.run(Action::Paste, handed(pane.now));
    assert_eq!(down(&mut pane), "two!");
}

#[test]
fn enter_runs_the_command_walked_to_which_is_then_the_newest_and_there_once() {
    let mut pane = knowing(&["one", "two"]);
    pane.types("draft");
    up(&mut pane);
    up(&mut pane);
    pane.enters();
    assert_eq!(
        pane.sent(),
        [b""; 0],
        "it is in the box, and runs at the next"
    );
    pane.enters();
    let sent = pane.sent();
    let line = sent.last().expect("a submit");
    assert!(line.windows(5).any(|part| part == b";one;"), "{sent:?}");
    pane.writes(&[&*takes(2), &ran("one")].concat());
    assert_eq!(pane.text(), "", "nor does the draft come back");
    assert_eq!(kept(&pane), ["one"]);
    let walked: Vec<String> = (0..4_u8).map(|_| up(&mut pane)).collect();
    assert_eq!(walked, ["one", "two", "one", "one"]);
}

// A line that was cut on its way is there to edit, and is the person's.
#[test]
fn a_command_walked_to_whose_line_was_cut_stays_with_no_walk_under_way() {
    let mut pane = knowing(&["one"]);
    up(&mut pane);
    pane.enters();
    pane.enters();
    pane.writes(&replies(2, None, "cut"));
    assert_eq!(pane.text(), "one");
    assert_eq!(down(&mut pane), "one");
    assert_eq!(kept(&pane), [""; 0], "it never ran");
}

#[test]
fn what_comes_back_from_the_shell_in_a_walk_goes_before_the_draft() {
    let mut pane = Pane::new();
    hears(&mut pane, Found::Before(entries(&["one"])));
    pane.writes(&opens());
    pane.passes(ASKS_AFTER);
    pane.types("draft");
    assert_eq!(up(&mut pane), "one");
    pane.writes(&replies(1, None, "line=ahead "));
    assert_eq!(pane.text(), "one");
    assert_eq!(
        (down(&mut pane).as_str(), pane.caret()),
        ("ahead draft", Some(11))
    );
}

#[test]
fn news_in_the_middle_of_a_walk_moves_nobody_and_is_there_to_walk_to() {
    let mut pane = Pane::at_a_prompt();
    assert_eq!(up(&mut pane), "", "nothing is read yet, and it waits not");
    pane.writes(&ran("since"));
    assert_eq!(up(&mut pane), "since");
    hears(&mut pane, Found::Before(entries(&["zero", "one"])));
    hears(&mut pane, Found::New(entries(&["elsewhere"])));
    assert_eq!(pane.text(), "since");
    assert_eq!(up(&mut pane), "one");
    let forward: Vec<String> = (0..3_u8).map(|_| down(&mut pane)).collect();
    assert_eq!(forward, ["since", "elsewhere", ""]);
}

#[test]
fn the_files_are_asked_for_as_a_walk_begins_and_not_in_one() {
    let mut pane = knowing(&["one", "two"]);
    pane.types("a");
    assert_eq!(pane.keeper.reads(), 0);
    up(&mut pane);
    assert_eq!(pane.keeper.reads(), 1);
    up(&mut pane);
    up(&mut pane);
    down(&mut pane);
    down(&mut pane);
    down(&mut pane);
    assert_eq!(pane.keeper.reads(), 0);
    up(&mut pane);
    assert_eq!(pane.keeper.reads(), 1);
    // With nothing to go back to too, as there may be by now.
    let mut empty = Pane::at_a_prompt();
    up(&mut empty);
    assert_eq!(empty.keeper.reads(), 1);
}

#[test]
fn the_files_are_asked_for_as_the_window_gains_the_keyboard_it_had_lost() {
    let mut pane = knowing(&["one"]);
    pane.gives(Input::FocusGained);
    assert_eq!(pane.keeper.reads(), 0, "it had it");
    pane.gives(Input::FocusLost);
    assert_eq!(pane.keeper.reads(), 0);
    pane.gives(Input::FocusGained);
    assert_eq!(pane.keeper.reads(), 1);
    hears(&mut pane, Found::New(entries(&["elsewhere"])));
    assert_eq!(up(&mut pane), "elsewhere", "at the first Up");
}

// What one runs while the other walks moves neither.
#[test]
fn every_pane_has_the_one_history_and_its_own_place_in_it() {
    let mut pane = knowing(&["one", "two"]);
    let left = pane.id;
    pane.router.run(Action::SplitRight, handed(pane.now));
    let right = every_pane(&pane.router)[1];
    pane.id = right;
    pane.writes(&opens());
    pane.types("right");
    assert_eq!(up(&mut pane), "two");
    assert_eq!(up(&mut pane), "one");
    pane.id = left;
    pane.writes(&ran("three"));
    pane.router.run(Action::FocusPaneLeft, handed(pane.now));
    assert_eq!(line_of(&pane, 0), "");
    pane.presses(named(NamedKey::ArrowUp), Modifiers::default());
    assert_eq!((line_of(&pane, 0), line_of(&pane, 1)), both("three", "one"));
    pane.router.run(Action::FocusPaneRight, handed(pane.now));
    let forward: Vec<String> = (0..3_u8).map(|_| down(&mut pane)).collect();
    assert_eq!(forward, ["two", "three", "right"]);
}

fn both(left: &str, right: &str) -> (String, String) {
    (left.to_owned(), right.to_owned())
}

// The line in the box of the pane so many from the left.
fn line_of(pane: &Pane, nth: usize) -> String {
    text_of(&pane.lines()[nth])
}

#[test]
fn each_command_a_shell_starts_is_kept_as_it_ran_with_when_two_between_two_takes_too() {
    let mut pane = Pane::at_a_prompt();
    let at = |seconds| Handed {
        date: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        ..any_moment()
    };
    let two = [ran("echo aheadls"), runs_line("printf %25s%0A 1")].concat();
    pane.desk.feed(pane.id, two.as_bytes());
    let _starts = pane.router.hear(News::Shell(pane.id), at(1_800_000_000));
    pane.desk.feed(pane.id, ends().as_bytes());
    let _ends = pane.router.hear(News::Shell(pane.id), at(1_800_000_009));
    let when = Some(1_800_000_000);
    assert_eq!(
        pane.keeper.kept(),
        [
            ("echo aheadls".to_owned(), when),
            ("printf %s\n 1".to_owned(), when)
        ]
    );
    assert_eq!(up(&mut pane), "printf %s\n 1");
    assert_eq!(up(&mut pane), "printf %s\n 1", "to its first row");
    assert_eq!(up(&mut pane), "echo aheadls");
}

#[test]
fn what_starts_with_a_blank_or_is_no_text_or_is_not_said_is_not_kept() {
    let mut pane = Pane::at_a_prompt();
    let too_long = ["\r\n", &mark_saying("C", "line-too-long;"), &ends()].concat();
    for none in [
        ran(" export TOKEN=x"),
        ran("%09ls"),
        ran("echo %FF"),
        too_long,
        [runs(), ends()].concat(),
    ] {
        pane.writes(&none);
    }
    assert_eq!(kept(&pane), [""; 0]);
    assert_eq!(up(&mut pane), "");
    // The same again is one to walk to, and in the file once for each run,
    // which says when it was last run.
    for _ in 0..2_u8 {
        pane.writes(&ran("ls"));
    }
    assert_eq!(kept(&pane), ["ls", "ls"]);
    assert_eq!(up(&mut pane), "ls");
    assert!(!pane.presses(named(NamedKey::ArrowUp), Modifiers::default()));
}

#[test]
fn a_command_that_runs_in_a_tab_behind_is_kept_as_it_starts() {
    let mut pane = Pane::at_a_prompt();
    pane.router.run(Action::NewTab, handed(pane.now));
    pane.writes(&ran("make"));
    assert_eq!(kept(&pane), ["make"]);
}

// Its pane is closed in the same change.
#[test]
fn the_exit_that_ends_a_shell_is_kept_whichever_take_finds_the_end() {
    let mut pane = Pane::at_a_prompt();
    pane.router.run(Action::SplitRight, handed(pane.now));
    pane.desk.feed(pane.id, runs_line("exit").as_bytes());
    pane.desk.end(pane.id);
    let _drawn = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    assert_eq!(kept(&pane), ["exit"]);
    assert_eq!(every_pane(&pane.router).len(), 1);

    // At the take before its program is told of the keyboard.
    let mut found_later = Pane::at_a_prompt();
    let first = found_later.id;
    found_later
        .router
        .run(Action::SplitRight, handed(found_later.now));
    found_later.desk.feed(first, runs_line("exit").as_bytes());
    found_later.desk.end(first);
    found_later
        .router
        .run(Action::FocusPaneLeft, handed(found_later.now));
    assert_eq!(kept(&found_later), ["exit"]);
    assert_eq!(every_pane(&found_later.router).len(), 1);
}

#[test]
fn with_the_keys_the_programs_the_arrows_are_its_own() {
    let mut pane = knowing(&["one"]);
    pane.writes(&runs_line("less"));
    pane.presses(named(NamedKey::ArrowUp), Modifiers::default());
    assert_eq!(pane.sent(), [b"\x1b[A"]);
    assert_eq!(pane.keeper.reads(), 0);
}

#[test]
fn no_line_of_the_log_and_no_router_printed_holds_a_command_run_before() {
    let (printed, lines) = logged(|| {
        let mut pane = knowing(&["secret"]);
        pane.types("covert");
        up(&mut pane);
        let walking = format!("{:?}", pane.router);
        pane.enters();
        pane.presses(typed("r"), ctrl());
        let searching = format!("{:?}", pane.router);
        pane.enters();
        pane.enters();
        pane.writes(&[&*takes(2), &runs_line("hushed")].concat());
        pane.presses(typed("c"), ctrl());
        pane.gives(Input::FocusLost);
        [walking, searching, format!("{:?}", pane.router)]
    });
    for text in printed.iter().chain(lines.iter().map(|(_, line)| line)) {
        for unsaid in ["secret", "covert", "hushed"] {
            assert!(!text.contains(unsaid), "{unsaid} is in {text}");
        }
    }
}
