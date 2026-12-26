// `[terminal] osc52_write`: a program in a pane may put text on the
// clipboard (OSC 52), at most once in a window of time for its pane, and
// none may read it.

use std::time::Duration;

use flux_clipboard::Held;
use flux_engine::{Live, PaneRules};
use flux_testlog::{at, logged};
use log::Level;

use crate::box_pane::Pane;
use crate::box_rules::the_file_has;
use crate::live::at_the_start;

// The old Flux's.
const WINDOW: Duration = Duration::from_millis(100);
const ALMOST: Duration = Duration::from_millis(99);
const A_MOMENT: Duration = Duration::from_millis(1);

// `a`, `b` and `c`, in base64.
const A: &str = "\x1b]52;c;YQ==\x07";
const B: &str = "\x1b]52;c;Yg==\x07";
const C: &str = "\x1b]52;c;Yw==\x07";
const READ: &str = "\x1b]52;c;?\x07";

fn held(pane: &Pane) -> Option<String> {
    pane.board.text()
}

// The settings file says no program may write, and the notice of the read
// has come down.
fn refusing(pane: &mut Pane) {
    let live = Live {
        rules: PaneRules {
            programs_copy: false,
            ..at_the_start().rules
        },
        ..at_the_start()
    };
    let _noticed = the_file_has(pane, live);
    pane.passes(Duration::from_secs(60));
}

#[test]
fn what_a_program_writes_is_on_the_clipboard_and_the_log_says_so_without_it() {
    let mut pane = Pane::new();
    let ((), lines) = logged(|| pane.writes(A));
    assert_eq!(held(&pane).as_deref(), Some("a"));
    let said = at(&lines, Level::Info);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].ends_with(": a program wrote the clipboard (OSC 52)"),
        "{}",
        said[0]
    );
    assert_eq!(pane.router.next_wake(pane.now), None, "nothing waits");
}

#[test]
fn of_the_writes_that_come_at_once_the_last_is_on_the_clipboard() {
    let mut pane = Pane::new();
    let ((), lines) = logged(|| pane.writes(&[A, B, READ, C].concat()));
    assert_eq!(held(&pane).as_deref(), Some("c"));
    let said = at(&lines, Level::Info);
    assert!(
        said.iter().any(|line| line.ends_with(
            "a program wrote the clipboard (OSC 52): the last of 3 writes, in place of the 2 before it"
        )),
        "{said:?}"
    );
}

#[test]
fn a_write_in_the_window_after_another_waits_for_its_end_and_only_the_last_is_kept() {
    let mut pane = Pane::new();
    pane.writes(A);
    pane.passes(A_MOMENT);
    pane.writes(B);
    assert_eq!(held(&pane).as_deref(), Some("a"), "it waits");
    let ends = pane.now + ALMOST;
    assert_eq!(pane.router.next_wake(pane.now), Some(ends));
    pane.passes(A_MOMENT);
    pane.writes(C);
    assert_eq!(held(&pane).as_deref(), Some("a"));
    assert_eq!(pane.router.next_wake(pane.now), Some(ends), "the same end");
    pane.passes(Duration::from_millis(97));
    assert_eq!(held(&pane).as_deref(), Some("a"), "a moment early");
    assert!(!pane.passes(A_MOMENT), "nothing is drawn for it");
    assert_eq!(held(&pane).as_deref(), Some("c"));
    assert_eq!(pane.router.next_wake(pane.now), None);
    // Carried out, it opens the next window: a write just after it waits.
    pane.passes(A_MOMENT);
    pane.writes(A);
    assert_eq!(held(&pane).as_deref(), Some("c"));
    pane.passes(WINDOW);
    assert_eq!(held(&pane).as_deref(), Some("a"));
    // With a window over and nothing waiting, a write is carried out as it
    // comes.
    pane.passes(WINDOW);
    pane.writes(B);
    assert_eq!(held(&pane).as_deref(), Some("b"));
}

#[test]
fn a_read_is_refused_whatever_the_settings_say_and_the_program_is_answered_nothing() {
    let mut pane = Pane::new();
    pane.board.hold(Held::Text("the person's".to_owned()));
    let ((), lines) = logged(|| pane.writes(&[READ, READ].concat()));
    assert_eq!(pane.sent(), Vec::<Vec<u8>>::new());
    assert_eq!(pane.board.reads(), 0, "it is not so much as read");
    assert_eq!(held(&pane).as_deref(), Some("the person's"));
    let said = at(&lines, Level::Info);
    assert_eq!(
        said.len(),
        1,
        "the first is said, and the second is not: {said:?}"
    );
    assert!(
        said[0].contains("a program asked to read the clipboard (OSC 52) and was refused"),
        "{}",
        said[0]
    );
}

#[test]
fn with_the_setting_off_no_program_writes_and_on_again_one_does() {
    let mut pane = Pane::new();
    refusing(&mut pane);
    let ((), lines) = logged(|| pane.writes(&[A, B].concat()));
    assert_eq!(held(&pane), None);
    let said = at(&lines, Level::Info);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("was refused: `[terminal] osc52_write` is off. Refusal 1 "),
        "{}",
        said[0]
    );
    let _noticed = the_file_has(&mut pane, at_the_start());
    pane.writes(C);
    assert_eq!(held(&pane).as_deref(), Some("c"));
}

// A write that waited while the setting was turned off is refused, as one
// asked for then would be.
#[test]
fn a_write_that_waits_is_dropped_where_the_setting_is_turned_off_meanwhile() {
    let mut pane = Pane::new();
    pane.writes(A);
    pane.passes(A_MOMENT);
    pane.writes(B);
    refusing(&mut pane);
    assert_eq!(held(&pane).as_deref(), Some("a"));
    assert_eq!(pane.router.next_wake(pane.now), None);
}

#[test]
fn an_ask_that_cannot_be_read_is_a_warning_that_says_why() {
    let mut pane = Pane::new();
    let ((), lines) = logged(|| pane.writes("\x1b]52;c;??\x07"));
    assert_eq!(held(&pane), None);
    let warned = at(&lines, Level::Warn);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("was refused: its text is not base64. Refusal 1 "),
        "{}",
        warned[0]
    );
}

#[test]
fn a_clipboard_that_does_not_take_the_text_is_a_warning() {
    let mut pane = Pane::new();
    pane.board.fail("no clipboard here");
    let ((), lines) = logged(|| pane.writes(A));
    let warned = at(&lines, Level::Warn);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("the clipboard did not take it: "),
        "{}",
        warned[0]
    );
    assert!(warned[0].contains("no clipboard here"), "{}", warned[0]);
}

// A pane whose shell has ended has no later moment to write in.
#[test]
fn the_write_that_waits_when_a_shell_ends_is_carried_out_at_once() {
    let mut pane = Pane::new();
    pane.writes(A);
    pane.passes(A_MOMENT);
    pane.desk.end(pane.id);
    pane.writes(B);
    assert_eq!(held(&pane).as_deref(), Some("b"));
}
