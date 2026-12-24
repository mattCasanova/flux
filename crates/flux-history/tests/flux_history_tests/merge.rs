use flux_history::{Entry, Merge};

use crate::helpers::{Ran, entries, said, untimed};

fn assert_laid(own: &[Ran<'_>], shell: &[Ran<'_>], list: &[Ran<'_>]) {
    let (_, laid) = Merge::at_start(entries(own), entries(shell));
    assert_eq!(said(&laid), list);
}

#[test]
fn the_two_files_are_laid_together_by_time_and_a_run_in_both_is_there_once() {
    let own = [
        ("old flux line", None),
        ("ls", None),
        ("run in flux", Some(150)),
        ("cargo test", Some(301)),
        ("only flux has this", Some(400)),
    ];
    let shell = [
        ("ls", Some(100)),
        ("run in flux", Some(150)),
        ("run in iterm", Some(200)),
        // The shell noted this a second before Flux did.
        ("cargo test", Some(300)),
        ("cargo test", Some(350)),
        ("run in iterm", Some(390)),
    ];
    let list = [
        // Not in the shell's file, and from before times.
        ("old flux line", None),
        ("ls", Some(100)),
        ("run in flux", Some(150)),
        ("run in iterm", Some(200)),
        ("cargo test", Some(350)),
        ("run in iterm", Some(390)),
        ("only flux has this", Some(400)),
    ];
    assert_laid(&own, &shell, &list);
}

#[test]
fn either_file_alone_is_the_list() {
    let both = [("ls", Some(100)), ("cd /tmp", Some(200))];
    assert_laid(&[], &both, &both);
    assert_laid(&both, &[], &both);
    assert_laid(&[], &[], &[]);
}

#[test]
fn a_shell_that_keeps_no_times_goes_first_less_what_flux_knows_the_time_of() {
    assert_laid(
        &[
            ("only in flux", Some(100)),
            ("git push", Some(300)),
            ("flux again", Some(350)),
        ],
        &[("ls", None), ("git push", None), ("pwd", None)],
        &[
            ("ls", None),
            ("pwd", None),
            ("only in flux", Some(100)),
            ("git push", Some(300)),
            ("flux again", Some(350)),
        ],
    );
}

#[test]
fn a_line_with_no_time_stays_behind_the_one_before_it() {
    let shell = [("a", None), ("b", Some(100)), ("c", None), ("d", Some(300))];
    let list = [
        ("a", None),
        ("b", Some(100)),
        ("c", None),
        ("flux", Some(200)),
        ("d", Some(300)),
    ];
    assert_laid(&[("flux", Some(200))], &shell, &list);
}

#[test]
fn times_out_of_order_are_put_in_order_and_of_one_moment_the_shells_goes_first() {
    assert_laid(
        &[("flux", Some(100)), ("late", Some(90))],
        &[
            ("c", Some(300)),
            ("a", Some(100)),
            ("b", Some(100)),
            ("future", Some(u64::MAX)),
        ],
        &[
            ("late", Some(90)),
            ("a", Some(100)),
            ("b", Some(100)),
            ("flux", Some(100)),
            ("c", Some(300)),
            ("future", Some(u64::MAX)),
        ],
    );
}

// Only Flux's own note of a run is matched away.
#[test]
fn quick_repeats_in_the_shell_are_all_kept() {
    let shell = [("ls", Some(100)), ("cd x", Some(101)), ("ls", Some(102))];
    assert_laid(&[], &shell, &shell);
    assert_laid(&[("ls", Some(101))], &shell, &shell);
}

#[test]
fn a_repeat_straight_after_is_one_and_says_when_it_was_last_run() {
    let twice = [("make", Some(100)), ("make", Some(9_000))];
    assert_laid(&twice, &[], &[("make", Some(9_000))]);
}

#[test]
fn a_run_is_matched_whatever_blanks_the_shell_tidied() {
    let own = [("git  status \t-s ", Some(101))];
    let shell = [("git status -s", Some(100))];
    assert_laid(&own, &shell, &shell);
}

#[test]
fn a_repeat_the_shell_kept_once_doubles_nothing() {
    let own = [
        ("aaa", Some(100)),
        ("bbb", Some(110)),
        ("ccc", Some(120)),
        ("ls", Some(130)),
        ("ls", Some(140)),
    ];
    let shell = untimed("ls old1 old2 aaa bbb ccc ls");
    let (mut merge, laid) = Merge::at_start(entries(&own), shell);
    assert_eq!(
        said(&laid),
        [
            ("old1", None),
            ("old2", None),
            ("aaa", Some(100)),
            ("bbb", Some(110)),
            ("ccc", Some(120)),
            ("ls", Some(140)),
        ]
    );
    // Another terminal then runs one of them, which is no run Flux made
    // before it started.
    let longer = untimed("ls old1 old2 aaa bbb ccc ls bbb");
    assert_eq!(said(&merge.new_in(longer)), [("bbb", None)]);
}

#[test]
fn no_more_is_given_than_a_history_keeps_and_the_oldest_go() {
    let many: Vec<String> = (0..12_000_u32).map(|nth| format!("c{nth}")).collect();
    let ran: Vec<Ran<'_>> = many.iter().map(|name| (&**name, Some(5))).collect();
    let (_, laid) = Merge::at_start(Vec::new(), entries(&ran));
    assert_eq!(laid.len(), 10_000);
    assert_eq!(laid.first().map(Entry::command), Some("c2000"));
    let mut later = Merge::default();
    assert_eq!(later.new_in(entries(&ran)), laid);
    assert_eq!(later.new_in(entries(&ran)), []);
}
