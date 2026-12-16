//! The shell's history file: laid together with Flux's own at
//! startup, and what it gains taken in after.

use super::*;

/// The shell's history is the history, every time Flux starts,
/// not only the first.
#[test]
fn the_shells_history_is_there_at_every_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    let shell = || vec![ran("ls", Some(100)), ran("cd /tmp", Some(200))];
    let h = CommandHistory::load(path.clone(), 100, shell());
    assert_eq!(commands(&h), shell());
    h.append_at("git status".into(), Some(300));

    let h2 = CommandHistory::load(path, 100, shell());
    assert_eq!(
        commands(&h2),
        vec![
            ran("ls", Some(100)),
            ran("cd /tmp", Some(200)),
            ran("git status", Some(300)),
        ]
    );
}

/// A command run in Flux is in both files. It is in the history
/// once, and the two files' commands are in the order they ran.
#[test]
fn the_two_files_are_laid_together_by_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(
        &path,
        "old flux line\nls\n: 150:0;run in flux\n: 301:0;cargo test\n: 400:0;only flux has this\n",
    )
    .unwrap();
    let shell = vec![
        ran("ls", Some(100)),
        ran("run in flux", Some(150)),
        ran("run in iterm", Some(200)),
        // The shell noted this a second before Flux did.
        ran("cargo test", Some(300)),
        ran("cargo test", Some(350)),
        ran("run in iterm", Some(390)),
    ];
    let h = CommandHistory::load(path, 100, shell);
    assert_eq!(
        commands(&h),
        vec![
            // Not in the shell's file, and from before times.
            ran("old flux line", None),
            ran("ls", Some(100)),
            ran("run in flux", Some(150)),
            ran("run in iterm", Some(200)),
            ran("cargo test", Some(350)),
            ran("run in iterm", Some(390)),
            ran("only flux has this", Some(400)),
        ]
    );
}

/// A shell that keeps no times (zsh without `EXTENDED_HISTORY`,
/// bash as it comes): its commands first, in its order, less
/// those Flux ran and so has a time for; then Flux's own.
#[test]
fn a_shell_history_without_times_goes_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(
        &path,
        ": 100:0;only in flux\n: 300:0;git push\n: 350:0;flux again\n",
    )
    .unwrap();
    let shell = vec![ran("ls", None), ran("git push", None), ran("pwd", None)];
    let h = CommandHistory::load(path, 100, shell.clone());
    assert_eq!(
        commands(&h),
        vec![
            ran("ls", None),
            ran("pwd", None),
            ran("only in flux", Some(100)),
            ran("git push", Some(300)),
            ran("flux again", Some(350)),
        ]
    );

    // Later the shell's file is longer by two: one run here, one
    // run in another terminal.
    h.append_at("make".into(), Some(400));
    let mut longer = shell;
    longer.extend([ran("make", None), ran("top", None)]);
    assert_eq!(h.take_in(longer.clone()), 1);
    assert_eq!(h.get(h.len() - 1).as_deref(), Some("top"));
    assert_eq!(h.take_in(longer), 0);
}

/// What other terminals have run since is taken in when asked,
/// and what Flux ran itself is not taken twice.
#[test]
fn commands_run_in_other_terminals_are_taken_in() {
    let dir = tempfile::tempdir().unwrap();
    let h = CommandHistory::load(
        dir.path().join("history"),
        100,
        vec![ran("ls", Some(100)), ran("pwd", Some(200))],
    );
    h.append_at("cargo build".into(), Some(301));
    let now = vec![
        ran("ls", Some(100)),
        ran("pwd", Some(200)),
        ran("echo same second", Some(200)),
        ran("cargo build", Some(300)),
        ran("vim notes", Some(310)),
    ];
    assert_eq!(h.take_in(now.clone()), 2);
    assert_eq!(
        commands(&h),
        vec![
            ran("ls", Some(100)),
            ran("pwd", Some(200)),
            ran("cargo build", Some(301)),
            ran("echo same second", Some(200)),
            ran("vim notes", Some(310)),
        ]
    );
    assert_eq!(h.take_in(now), 0, "nothing new the second time");
}

/// A terminal that saves its history when it closes writes
/// commands older than ones already read. They are taken all
/// the same, whatever times the file already holds.
#[test]
fn a_command_saved_late_is_not_lost() {
    let dir = tempfile::tempdir().unwrap();
    let h = CommandHistory::load(
        dir.path().join("history"),
        100,
        vec![
            ran("a", Some(100)),
            ran("b", Some(200)),
            ran("z", Some(9_999_999_999)),
        ],
    );
    let now = vec![
        ran("a", Some(100)),
        ran("terraform apply", Some(150)),
        ran("b", Some(200)),
        ran("z", Some(9_999_999_999)),
    ];
    assert_eq!(h.take_in(now.clone()), 1);
    assert_eq!(h.get(h.end() - 1).as_deref(), Some("terraform apply"));
    assert_eq!(h.take_in(now), 0);
}

/// However many commands Flux has run, the shell writing them
/// down later adds none of them a second time.
#[test]
fn many_commands_saved_by_the_shell_later_are_not_doubled() {
    let dir = tempfile::tempdir().unwrap();
    let mut shell = vec![ran("x", Some(100))];
    let h = CommandHistory::load(dir.path().join("history"), 10_000, shell.clone());
    for i in 0..250 {
        h.append_at(format!("command {i}"), Some(1_000 + i * 10));
        shell.push(ran(&format!("command {i}"), Some(1_001 + i * 10)));
    }
    shell.push(ran("from iterm", Some(5_000)));
    assert_eq!(h.take_in(shell.clone()), 1);
    assert_eq!(h.len(), 252);
    assert_eq!(h.get(h.end() - 1).as_deref(), Some("from iterm"));
    assert_eq!(h.take_in(shell.clone()), 0);

    // And at the next start they are still each there once.
    let again = CommandHistory::load(dir.path().join("history"), 10_000, shell);
    assert_eq!(again.len(), 252);
}

/// bash, and zsh when it trims, cut the file from the front: it
/// can gain commands and be no longer. What follows the end of
/// the file as it was is what is new.
#[test]
fn a_shell_history_without_times_that_was_cut_still_gives_what_is_new() {
    let names = |names: &[&str]| names.iter().map(|n| ran(n, None)).collect::<Vec<_>>();
    let dir = tempfile::tempdir().unwrap();
    let h = CommandHistory::load(
        dir.path().join("history"),
        100,
        names(&["c0", "c1", "c2", "c3", "c4"]),
    );
    assert_eq!(h.take_in(names(&["c1", "c2", "c3", "c4", "brand new"])), 1);
    assert_eq!(h.get(h.end() - 1).as_deref(), Some("brand new"));
    // A command already there, run again elsewhere, is new too.
    assert_eq!(h.take_in(names(&["c3", "c4", "brand new", "c1", "c4"])), 2);
    assert_eq!(h.take_in(names(&["c3", "c4", "brand new", "c1", "c4"])), 0);
    // Rewritten beyond telling: nothing is called new.
    assert_eq!(h.take_in(names(&["p", "q"])), 0);
    assert_eq!(h.take_in(names(&["p", "q", "r"])), 1);
}

#[test]
fn where_the_new_commands_begin() {
    let list = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(fresh_from(&[], &list(&["a", "b"])), 0);
    assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["a", "b"])), 2);
    assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["a", "b", "c"])), 2);
    assert_eq!(fresh_from(&list(&["a", "b"]), &list(&["b", "c"])), 1, "cut");
    assert_eq!(
        fresh_from(&list(&["a", "b"]), &list(&["x", "y"])),
        2,
        "gone"
    );
    assert_eq!(fresh_from(&list(&["a", "b"]), &[]), 0);
    // A file that only grew: what follows where it ended.
    assert_eq!(
        fresh_from(&list(&["ls", "ls"]), &list(&["ls", "ls", "ls", "pwd"])),
        2
    );
    assert_eq!(fresh_from(&list(&["ls"]), &list(&["ls", "pwd", "ls"])), 1);
    // Cut from the front: the last place the old end is found.
    assert_eq!(
        fresh_from(&list(&["x", "ls", "ls"]), &list(&["ls", "ls", "ls", "pwd"])),
        3
    );
    // The old end is two commands here, not its last alone: `ls`
    // was run again since.
    assert_eq!(
        fresh_from(
            &list(&["x", "pwd", "ls"]),
            &list(&["pwd", "ls", "cd", "ls"])
        ),
        2
    );
    let long: Vec<String> = (0..20).map(|i| format!("c{i}")).collect();
    let mut longer = long[5..].to_vec();
    longer.push("new".into());
    assert_eq!(fresh_from(&long, &longer), 15);
}

/// The same command run three seconds running in a shell is
/// three runs. Only Flux's own note of a run is matched away.
#[test]
fn quick_repeats_in_the_shell_are_all_kept() {
    let dir = tempfile::tempdir().unwrap();
    let shell = vec![
        ran("ls", Some(100)),
        ran("cd x", Some(101)),
        ran("ls", Some(102)),
    ];
    let h = CommandHistory::load(dir.path().join("history"), 100, shell.clone());
    assert_eq!(commands(&h), shell);

    let h = CommandHistory::load(dir.path().join("none"), 100, vec![]);
    assert_eq!(h.take_in(shell.clone()), 3);
    assert_eq!(commands(&h), shell);

    // Flux ran one `ls`: one of the shell's is that run, and the
    // other stays.
    let h = CommandHistory::in_memory(100);
    h.append_at("ls".into(), Some(100));
    assert_eq!(h.take_in(shell.clone()), 2);
    assert_eq!(commands(&h), shell);
}

/// A shell may tidy the blanks off a line. It is still the run
/// Flux noted.
#[test]
fn a_run_is_matched_whatever_blanks_end_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(&path, ": 101:0;git status \n").unwrap();
    let h = CommandHistory::load(path, 100, vec![ran("git status", Some(100))]);
    assert_eq!(commands(&h), vec![ran("git status", Some(100))]);
    h.append_at("make  ".into(), Some(200));
    h.append_at("git  log   -3".into(), Some(210));
    assert_eq!(
        h.take_in(vec![
            ran("git status", Some(100)),
            ran("make", Some(201)),
            ran("git log -3", Some(210)),
        ]),
        0
    );
}

/// Only a run of Flux's own within a moment of the shell's line
/// is that line. The same command run in another terminal an
/// hour on is another run, and is taken.
#[test]
fn a_later_run_elsewhere_is_not_taken_for_flux_s_own() {
    let h = CommandHistory::in_memory(100);
    h.append_at("make".into(), Some(100));
    h.append_at("vim".into(), Some(110));
    assert_eq!(h.take_in(vec![ran("make", Some(3_700))]), 1);
    assert_eq!(
        h.take_in(vec![ran("make", Some(3_700)), ran("make", Some(101))]),
        0
    );
    assert_eq!(
        commands(&h),
        vec![
            ran("make", Some(100)),
            ran("vim", Some(110)),
            ran("make", Some(3_700)),
        ]
    );
}

/// At the same second the shell's line goes before Flux's own.
#[test]
fn at_the_same_time_the_shell_s_line_goes_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(&path, ": 100:0;from flux\n").unwrap();
    let h = CommandHistory::load(path, 100, vec![ran("from the shell", Some(100))]);
    assert_eq!(
        commands(&h),
        vec![
            ran("from the shell", Some(100)),
            ran("from flux", Some(100))
        ]
    );
}

/// A shell without times, a command run twice running in Flux,
/// and the shell keeping it once: nothing is doubled.
#[test]
fn a_repeat_the_shell_kept_once_doubles_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(
        &path,
        ": 100:0;aaa\n: 110:0;bbb\n: 120:0;ccc\n: 130:0;ls\n: 140:0;ls\n",
    )
    .unwrap();
    let shell = ["ls", "old1", "old2", "aaa", "bbb", "ccc", "ls"]
        .map(|command| ran(command, None))
        .to_vec();
    let h = CommandHistory::load(path, 100, shell.clone());
    assert_eq!(
        commands(&h),
        vec![
            ran("old1", None),
            ran("old2", None),
            ran("aaa", Some(100)),
            ran("bbb", Some(110)),
            ran("ccc", Some(120)),
            ran("ls", Some(140)),
        ]
    );
    // Another terminal then runs one of them: it is new, and is
    // not taken for a run Flux made before it started.
    let mut longer = shell;
    longer.push(ran("bbb", None));
    assert_eq!(h.take_in(longer), 1);
    assert_eq!(h.get(h.end() - 1).as_deref(), Some("bbb"));
}

/// A shell without times writes what Flux ran: those lines are
/// Flux's runs, whatever was run between them, and the rest are
/// another terminal's.
#[test]
fn a_shell_without_times_writing_flux_s_runs_adds_only_the_rest() {
    let h = CommandHistory::in_memory(100);
    assert_eq!(h.take_in(vec![ran("ls", None)]), 1);
    h.append_at("make".into(), Some(100));
    h.append_at("vim notes".into(), Some(110));
    let now = ["ls", "make", "top", "vim  notes ", "make"].map(|c| ran(c, None));
    assert_eq!(h.take_in(now.to_vec()), 2);
    assert_eq!(
        commands(&h),
        vec![
            ran("ls", None),
            ran("make", Some(100)),
            ran("vim notes", Some(110)),
            ran("top", None),
            ran("make", None),
        ]
    );
}
