//! Commands run in Flux: kept, capped, searched, saved to Flux's
//! file and read back, each with when it ran.

use super::*;

#[test]
fn in_memory_append_and_get() {
    let h = CommandHistory::in_memory(100);
    h.append("ls".into());
    h.append("cd /tmp".into());
    assert_eq!(h.len(), 2);
    assert_eq!(h.get(0).as_deref(), Some("ls"));
    assert_eq!(h.get(1).as_deref(), Some("cd /tmp"));
}

#[test]
fn suppresses_duplicate_consecutive() {
    let h = CommandHistory::in_memory(100);
    h.append_at("ls".into(), Some(10));
    h.append_at("ls".into(), Some(90));
    assert_eq!(commands(&h), vec![ran("ls", Some(90))], "when it last ran");
}

#[test]
fn allows_non_consecutive_duplicates() {
    let h = CommandHistory::in_memory(100);
    h.append("ls".into());
    h.append("cd /tmp".into());
    h.append("ls".into());
    assert_eq!(h.len(), 3);
}

#[test]
fn suppresses_empty() {
    let h = CommandHistory::in_memory(100);
    h.append(String::new());
    h.append("   ".into());
    assert_eq!(h.len(), 0);
    assert!(h.is_empty());
}

#[test]
fn rolling_cap() {
    let h = CommandHistory::in_memory(3);
    for command in ["a", "b", "c", "d"] {
        h.append(command.into());
    }
    assert_eq!(h.len(), 3);
    // A place is a command's for good: `a` had 0 and is gone,
    // `b` is still at 1.
    assert_eq!((h.first(), h.end()), (1, 4));
    assert_eq!(h.get(0), None);
    assert_eq!(h.get(1).as_deref(), Some("b"));
    assert_eq!(h.get(3).as_deref(), Some("d"));
    assert_eq!(h.holding(&[]), vec![1, 2, 3]);
}

/// Every pane is given a clone, and a command run in one is there
/// in the others.
#[test]
fn clones_are_the_same_history() {
    let one = CommandHistory::in_memory(100);
    let other = one.clone();
    one.append("cargo test".into());
    assert_eq!(other.get(0).as_deref(), Some("cargo test"));
    other.append("git push".into());
    assert_eq!(one.len(), 2);
}

#[test]
fn persists_and_reloads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    {
        let h = CommandHistory::load(path.clone(), 100, vec![]);
        h.append("one".into());
        h.append("two".into());
    }
    let h2 = CommandHistory::load(path, 100, vec![]);
    assert_eq!(h2.len(), 2);
    assert_eq!(h2.get(0).as_deref(), Some("one"));
    assert_eq!(h2.get(1).as_deref(), Some("two"));
}

/// Newlines and backslashes in a command come back as they were:
/// `echo "a\nb"` holds a backslash and an `n`, not a newline.
#[test]
fn a_command_comes_back_as_it_was_typed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    let typed = [
        "for f in *; do\n  echo $f\ndone",
        r#"echo "a\nb""#,
        r"printf '%s\\n' x \",
        "a\\\nb",
    ];
    {
        let h = CommandHistory::load(path.clone(), 100, vec![]);
        for (i, command) in (0u64..).zip(typed.iter()) {
            h.append_at(command.to_string(), Some(i));
        }
    }
    let file = std::fs::read_to_string(&path).unwrap();
    assert_eq!(file.lines().count(), typed.len(), "a line each: {file:?}");
    let h2 = CommandHistory::load(path, 100, vec![]);
    for (i, command) in typed.iter().enumerate() {
        assert_eq!(h2.get(i).as_deref(), Some(*command));
    }
}

#[test]
fn searching_finds_each_command_once_where_it_last_ran() {
    let h = CommandHistory::in_memory(100);
    for command in ["git pull", "Cargo Build", "git push", "git pull", "ls"] {
        h.append(command.into());
    }
    assert_eq!(h.holding(&["git".into()]), vec![2, 3]);
    assert_eq!(h.holding(&["p".into(), "git".into()]), vec![2, 3]);
    assert_eq!(h.holding(&["cargo".into()]), vec![1]);
    assert_eq!(h.holding(&[]), vec![1, 2, 3, 4]);
    assert_eq!(h.holding(&["nope".into()]), Vec::<usize>::new());
}

#[test]
fn the_cap_drops_the_oldest_at_load() {
    let shell = (0..10).map(|i| ran(&format!("c{i}"), Some(i))).collect();
    let dir = tempfile::tempdir().unwrap();
    let h = CommandHistory::load(dir.path().join("history"), 4, shell);
    assert_eq!(h.len(), 4);
    assert_eq!(h.get(h.first()).as_deref(), Some("c6"));
}

/// A command typed with a blank before it is kept out of the
/// history, as the shells do it.
#[test]
fn a_command_with_a_blank_before_it_is_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    let h = CommandHistory::load(path.clone(), 100, vec![]);
    h.append(" export TOKEN=hunter2".into());
    h.append("\tsecret".into());
    h.append("ls".into());
    assert_eq!(h.len(), 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 1);
}

/// A command run again straight away is one line, and the file
/// keeps when it was last run.
#[test]
fn a_repeat_keeps_its_newer_time_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    {
        let h = CommandHistory::load(path.clone(), 100, vec![]);
        h.append_at("make".into(), Some(100));
        h.append_at("make".into(), Some(9_000));
    }
    let h = CommandHistory::load(path, 100, vec![]);
    assert_eq!(commands(&h), vec![ran("make", Some(9_000))]);
}

/// An old line of Flux's file, from before times were kept, is
/// read as it always was: only `\n` meant anything in it.
#[test]
fn an_old_line_is_read_as_it_was_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history");
    std::fs::write(&path, "printf 'a\\\\tb'\necho x\\ny\n").unwrap();
    let h = CommandHistory::load(path, 100, vec![]);
    assert_eq!(h.get(0).as_deref(), Some(r"printf 'a\\tb'"));
    assert_eq!(h.get(1).as_deref(), Some("echo x\ny"));
}

#[test]
fn a_command_is_kept_with_when_it_ran() {
    let dir = std::env::temp_dir().join(format!("flux-histtime-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("history");
    // Lines from before times were kept, and one with a time.
    std::fs::write(&path, "ls\n: 1700000000:0;git pull\necho a\\nb\n").unwrap();
    let history = CommandHistory::load(path.clone(), 100, Vec::new());
    // Those without a time are the oldest.
    assert_eq!(history.get(0).as_deref(), Some("ls"));
    assert_eq!(history.at(0), None);
    assert_eq!(history.get(1).as_deref(), Some("echo a\nb"));
    assert_eq!(history.get(2).as_deref(), Some("git pull"));
    assert_eq!(history.at(2), Some(1_700_000_000));

    history.append_at("cargo test\n--all".into(), Some(1_800_000_000));
    let reloaded = CommandHistory::load(path, 100, Vec::new());
    assert_eq!(reloaded.len(), 4);
    assert_eq!(reloaded.get(3).as_deref(), Some("cargo test\n--all"));
    assert_eq!(reloaded.at(3), Some(1_800_000_000));
    assert_eq!(reloaded.at(0), None, "old lines are left as they were");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn how_long_ago_is_said_as_a_person_would() {
    let now = 2_000_000_000;
    let said = |secs: u64| ago(now - secs, now);
    assert_eq!(said(5), "just now");
    assert_eq!(said(60), "1 minute ago");
    assert_eq!(said(59 * 60), "59 minutes ago");
    assert_eq!(said(3_600), "1 hour ago");
    assert_eq!(said(4 * 3_600), "4 hours ago");
    assert_eq!(said(86_400), "1 day ago");
    assert_eq!(said(6 * 86_400), "6 days ago");
    assert_eq!(said(7 * 86_400), "1 week ago");
    assert_eq!(said(13 * 86_400), "1 week ago");
    assert_eq!(said(14 * 86_400), "2 weeks ago");
    assert_eq!(said(95 * 86_400), "3 months ago");
    assert_eq!(said(800 * 86_400), "2 years ago");
    assert_eq!(ago(now + 50, now), "just now", "a clock that went back");
}

/// A panic in a thread that holds the history must not take the
/// history with it: the commands are still there, and the log says
/// what happened, once.
#[test]
fn a_panic_while_the_history_is_held_is_logged_and_the_commands_kept() {
    use crate::test_log::{at, logged};
    let history = CommandHistory::in_memory(10);
    history.append("ls".into());
    let held = history.clone();
    let panicked = std::thread::spawn(move || {
        let _store = held.store();
        panic!("a panic with the history held");
    })
    .join();
    assert!(panicked.is_err());

    let (kept, log) = logged(|| commands(&history));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0, "ls");
    assert_eq!(
        at(&log, log::Level::Error),
        [
            "the command history's lock was held by a thread that panicked; the commands it left are used as they are"
        ]
    );
    let ((), log) = logged(|| history.append("pwd".into()));
    assert!(log.is_empty(), "said once, not at every use: {log:?}");
    assert_eq!(commands(&history).len(), 2);
}

/// No history file yet is the first run, and nothing to warn of. A
/// file that is there and cannot be opened is said in the log, and
/// the history starts empty.
#[test]
fn only_a_history_that_cannot_be_opened_is_warned_of() {
    use crate::test_log::{at, logged};
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("history");
    let (history, log) = logged(|| CommandHistory::load(missing, 10, vec![]));
    assert_eq!(history.len(), 0);
    assert_eq!(at(&log, log::Level::Warn), [""; 0]);

    // A path that goes through a file is not "not found".
    let file = dir.path().join("a_file");
    std::fs::write(&file, "x").unwrap();
    let through = file.join("history");
    let (history, log) = logged(|| CommandHistory::load(through.clone(), 10, vec![]));
    assert_eq!(history.len(), 0);
    let warned = at(&log, log::Level::Warn);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].starts_with(&format!(
            "Failed to load history from {}: ",
            through.display()
        )),
        "{warned:?}"
    );
}
