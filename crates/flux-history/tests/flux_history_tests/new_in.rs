use flux_history::{Begins, Merge, of_zsh};

use crate::helpers::{Ran, entries, entry, said, untimed};

fn after_the_start(shell: &[Ran<'_>]) -> Merge {
    Merge::at_start(Vec::new(), entries(shell)).0
}

fn assert_new(merge: &mut Merge, shell: &[Ran<'_>], new: &[Ran<'_>]) {
    assert_eq!(said(&merge.new_in(entries(shell))), new);
}

#[test]
fn what_other_terminals_ran_is_new_once_and_what_flux_ran_is_not() {
    let mut merge = after_the_start(&[("ls", Some(100)), ("pwd", Some(200))]);
    merge.ran_here(&entry(("cargo build", Some(301))));
    let now = [
        ("ls", Some(100)),
        ("pwd", Some(200)),
        ("echo same second", Some(200)),
        ("cargo build", Some(300)),
        ("vim notes", Some(310)),
    ];
    let new = [("echo same second", Some(200)), ("vim notes", Some(310))];
    assert_new(&mut merge, &now, &new);
    assert_new(&mut merge, &now, &[]);
}

// A terminal that saves as it closes writes commands older than those read.
#[test]
fn a_command_saved_late_is_not_lost() {
    let was = [("a", Some(100)), ("b", Some(200)), ("z", Some(9_999_999))];
    let mut merge = after_the_start(&was);
    let now = [
        ("a", Some(100)),
        ("late", Some(150)),
        ("b", Some(200)),
        ("z", Some(9_999_999)),
    ];
    assert_new(&mut merge, &now, &[("late", Some(150))]);
    assert_new(&mut merge, &now, &[]);
}

#[test]
fn many_commands_the_shell_saves_later_are_not_doubled() {
    let mut merge = after_the_start(&[("x", Some(100))]);
    let names: Vec<String> = (0..250_u8).map(|nth| format!("command {nth}")).collect();
    let mut shell = vec![("x", Some(100))];
    for (nth, name) in (0..).zip(&names) {
        merge.ran_here(&entry((name, Some(1_000 + nth * 10))));
        shell.push((name, Some(1_001 + nth * 10)));
    }
    shell.push(("from iterm", Some(5_000)));
    assert_new(&mut merge, &shell, &[("from iterm", Some(5_000))]);
    assert_new(&mut merge, &shell, &[]);
}

// bash, and zsh as it trims, cut the file from the front: it can gain
// commands and be no longer.
#[test]
fn a_file_with_no_times_that_was_cut_still_gives_what_is_new() {
    let (mut merge, _) = Merge::at_start(Vec::new(), untimed("c0 c1 c2 c3 c4"));
    for (now, new) in [
        ("c1 c2 c3 c4 brand-new", "brand-new"),
        // One already there, run again elsewhere, is new too.
        ("c3 c4 brand-new c1 c4", "c1 c4"),
        ("c3 c4 brand-new c1 c4", ""),
        // Beyond telling: nothing is called new.
        ("p q", ""),
        ("p q r", "r"),
    ] {
        assert_eq!(merge.new_in(untimed(now)), untimed(new), "{now}");
    }
}

#[test]
fn a_file_with_no_times_caught_empty_or_half_written_makes_none_of_the_old_new() {
    let (mut merge, _) = Merge::at_start(Vec::new(), untimed("c0 c1 c2 c3 c4"));
    for (now, new) in [
        ("", ""),
        ("c0 c1", ""),
        ("c0", ""),
        ("c0 c1 c2 c3 c4 since", "since"),
        ("c0 c1 c2", ""),
        ("c0 c1 c2 c3 c4 since", ""),
    ] {
        assert_eq!(merge.new_in(untimed(now)), untimed(new), "{now}");
    }
    // One that was emptied for good starts anew with its first command.
    for (now, new) in [("", ""), ("x", ""), ("x y", "y")] {
        assert_eq!(merge.new_in(untimed(now)), untimed(new), "{now}");
    }
}

#[test]
fn a_run_elsewhere_an_hour_on_is_another_and_one_within_the_moment_is_fluxs_own() {
    let mut merge = Merge::default();
    merge.ran_here(&entry(("make", Some(100))));
    assert_new(
        &mut merge,
        &[("make", Some(3_700))],
        &[("make", Some(3_700))],
    );
    assert_new(
        &mut merge,
        &[("make", Some(3_700)), ("make", Some(102))],
        &[],
    );
    merge.ran_here(&entry(("make", Some(5_000))));
    assert_new(
        &mut merge,
        &[("make", Some(5_003))],
        &[("make", Some(5_003))],
    );
}

#[test]
fn of_three_quick_runs_the_one_flux_noted_is_struck_and_the_others_stay() {
    let mut merge = Merge::default();
    merge.ran_here(&entry(("ls", Some(100))));
    let shell = [("ls", Some(100)), ("cd x", Some(101)), ("ls", Some(102))];
    assert_new(
        &mut merge,
        &shell,
        &[("cd x", Some(101)), ("ls", Some(102))],
    );
}

#[test]
fn a_shell_with_no_times_that_writes_fluxs_runs_adds_only_the_rest() {
    let mut merge = Merge::default();
    assert_eq!(merge.new_in(untimed("ls")), untimed("ls"));
    merge.ran_here(&entry(("make", Some(100))));
    merge.ran_here(&entry(("vim notes", Some(110))));
    let now = ["ls", "make", "top", "vim  notes ", "make"].map(|command| (command, None));
    assert_new(&mut merge, &now, &[("top", None), ("make", None)]);
}

#[test]
fn nothing_of_a_history_is_printed_nor_how_much_there_is() {
    let shell = entries(&[("secret", Some(12_345))]);
    let (merge, laid) = Merge::at_start(Vec::new(), shell);
    let mut history = flux_history::History::new();
    history.put_after(laid.clone());
    for printed in [
        format!("{merge:?}"),
        format!("{history:?}"),
        format!("{:?}", laid[0]),
        format!("{:?}", of_zsh(b"secret\n", Begins::AtTheStart)),
    ] {
        assert_eq!(printed, "hidden");
    }
}
