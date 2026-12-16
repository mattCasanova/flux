//! Tests of which command a word is an argument of, and of variables
//! that name no folder.

use super::typed::{tab, taken};
use super::*;

/// The command and the start of the word to complete at the end of
/// `line`.
fn found(line: &str) -> Option<(&str, usize)> {
    Autocomplete::should_trigger(line, line.len()).map(|token| (token.command, token.start))
}

/// The command is that of the simple command the cursor is in: what
/// follows the last `;`, `|`, `&&`, `(` and the like.
#[test]
fn the_command_is_the_one_the_cursor_is_in() {
    let cases = [
        ("cd /tmp; ls fo", Some(("ls", 12))),
        ("cd /tmp;ls fo", Some(("ls", 11))),
        ("echo hi | cat fo", Some(("cat", 14))),
        ("make && cd sr", Some(("cd", 11))),
        ("make || ls sr", Some(("ls", 11))),
        ("sleep 1 & ls sr", Some(("ls", 13))),
        ("(cd sr", Some(("cd", 4))),
        ("echo $(ls sr", Some(("ls", 10))),
        ("echo \"$(ls sr", Some(("ls", 11))),
        ("echo `ls sr", Some(("ls", 9))),
        ("echo hi\nls sr", Some(("ls", 11))),
        ("ls > out; cat ou", Some(("cat", 14))),
        ("ls 2>&1 sr", Some(("ls", 8))),
        // A separator inside quotes is not one.
        ("echo 'a; ls' fo", None),
        ("echo \"a | ls\" fo", None),
        ("echo a\\; ls fo", None),
        // A command with a substitution in it is lost track of…
        ("ls $(pwd)/fo", None),
        ("ls `pwd`/fo", None),
        ("echo $(ls a) fo", None),
        ("echo `ls a` fo", None),
        // …until the next one starts, in the quote it was left in.
        ("echo $(date); ls sr", Some(("ls", 17))),
        ("echo `date`; ls sr", Some(("ls", 16))),
        ("echo \"$(date)\"; ls sr", Some(("ls", 19))),
        ("echo \"$(date); ls sr", None),
        ("echo \"`date`; ls sr", None),
        // A `(…)` that has closed is only a command that ended.
        ("(cd /tmp) && ls sr", Some(("ls", 16))),
        // A `#` starts a comment only where a word would start.
        ("# ls fo", None),
        ("ls x #fo", None),
        ("ls a#b", Some(("ls", 3))),
    ];
    for (line, wanted) in cases {
        assert_eq!(found(line), wanted, "{line:?}");
    }
}

/// Assignments before the command, and the words that run another
/// command (`sudo`, `env`, `time`…) with their options, are passed
/// over.
#[test]
fn assignments_and_wrappers_before_the_command_are_passed_over() {
    let cases = [
        ("sudo ls /tm", Some(("ls", 8))),
        ("VAR=x ls /tm", Some(("ls", 9))),
        ("A=1 B=\"two words\" ls /tm", Some(("ls", 21))),
        ("time ls /tm", Some(("ls", 8))),
        ("sudo -n env X=1 nohup cat fo", Some(("cat", 26))),
        ("exec command builtin noglob cd sr", Some(("cd", 31))),
        ("time -p ls sr", Some(("ls", 11))),
        ("_A=1 ls /tm", Some(("ls", 8))),
        // Not a name a variable can have: the word is the command.
        ("1x=2 ls /tm", None),
        ("./a=b ls /tm", None),
        ("=b ls /tm", None),
        // Still on the way to a command.
        ("sudo l", None),
        ("sudo ", None),
        ("X=1 ", None),
        ("sudo -", None),
        // The command of a wrapper that is not a path command.
        ("sudo echo fo", None),
    ];
    for (line, wanted) in cases {
        assert_eq!(found(line), wanted, "{line:?}");
    }
}

/// A word starts where the shell says it does: an escaped or quoted
/// blank is part of it.
#[test]
fn a_quoted_or_escaped_blank_does_not_start_a_word() {
    let cases = [
        ("ls My\\ Do", 3),
        ("ls \"My Do", 3),
        ("ls 'My Do", 3),
        ("ls a\\ b/c", 3),
        ("ls \"a b\" c", 9),
        ("ls 'a b'c\\ d", 3),
        ("ls \"a\\\" b", 3),
        ("ls x ", 5),
    ];
    for (line, start) in cases {
        assert_eq!(found(line), Some(("ls", start)), "{line:?}");
    }
}

/// A variable that is not set, or is empty, names no folder: nothing
/// is offered, where the shell's own folder (or the root) used to be
/// listed. So with every `$` form that is not a plain variable.
#[test]
fn a_variable_that_names_nothing_offers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("sub")).unwrap();
    for line in [
        "ls $FLUX_UNSET",
        "ls $FLUX_UNSET/",
        "ls $FLUX_UNSET/su",
        "ls ${FLUX_UNSET}/",
        "ls $$/",
        "ls $0/",
        "ls $1/",
        "ls $9/",
        "ls $?/",
        "ls $@/",
        "ls $*/",
        "ls $#/",
        "ls $!/",
        "ls $-/",
        "ls ${FLUX_T:-y}/",
        "ls ${FLUX_T",
        "ls ${FLUX_T/",
        "ls sub/$FLUX_UNSET",
    ] {
        let ac = tab(Some(dir.path()), line, dir.path().to_str().unwrap()).unwrap();
        assert!(
            !ac.active(),
            "{line:?} offers {:?}",
            ac.visible_candidates()
        );
    }
    // Empty, as `FLUX_T=` leaves it.
    for line in ["ls $FLUX_T", "ls $FLUX_T/", "ls $FLUX_T/su"] {
        assert!(
            !tab(Some(dir.path()), line, "").unwrap().active(),
            "{line:?}"
        );
    }
    // Set: followed. In single quotes it is not a variable at all.
    let set = tab(
        Some(Path::new("/")),
        "ls $FLUX_T/su",
        dir.path().to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(taken(&set, "ls $FLUX_T/su"), "ls $FLUX_T/sub/");
    // A `$` with no name after it is only itself.
    fs::create_dir_all(dir.path().join("$/alone")).unwrap();
    let lone = tab(Some(dir.path()), "ls $/", "").unwrap();
    assert_eq!(taken(&lone, "ls $/"), "ls $/alone/");
    // A name ends at the first character a name cannot have.
    fs::create_dir_all(dir.path().join("sub.d/deep")).unwrap();
    let dotted = tab(
        Some(Path::new("/")),
        "ls $FLUX_T.d/",
        &format!("{}/sub", dir.path().display()),
    );
    assert_eq!(
        taken(&dotted.unwrap(), "ls $FLUX_T.d/"),
        "ls $FLUX_T.d/deep/"
    );
    fs::create_dir_all(dir.path().join("$FLUX_T/in")).unwrap();
    let literal = tab(Some(dir.path()), "ls '$FLUX_T'/", "/nowhere").unwrap();
    assert_eq!(taken(&literal, "ls '$FLUX_T'/"), "ls '$FLUX_T'/in/");
}

/// Variables are looked up in Flux's own environment. (`cargo test`
/// sets `CARGO_MANIFEST_DIR` to this crate's folder, which holds
/// `src`.)
#[test]
fn a_variable_of_the_environment_is_followed() {
    let line = "ls $CARGO_MANIFEST_DIR/sr";
    let word = Autocomplete::should_trigger(line, line.len()).unwrap();
    let mut ac = Autocomplete::default();
    ac.trigger(Some(Path::new("/")), &word).unwrap();
    assert_eq!(taken(&ac, line), "ls $CARGO_MANIFEST_DIR/src/");
    assert_eq!(ac.listed(), Path::new(env!("CARGO_MANIFEST_DIR")));
}

/// A folder that is not there is no news. One that cannot be looked
/// at is said in the log, and nothing is offered. (A name too long
/// for any disk is refused before it is looked for.)
#[test]
fn a_folder_that_cannot_be_looked_at_is_said() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file"), "").unwrap();
    for line in ["ls gone/", "ls gone/deeper/x", "ls file/"] {
        let (ac, log) = flux_testlog::logged(|| tab(Some(dir.path()), line, "").unwrap());
        assert!(!ac.active(), "{line:?}");
        assert_eq!(
            flux_testlog::at(&log, log::Level::Warn),
            [""; 0],
            "{line:?}"
        );
    }
    let line = format!("ls {}/", "x".repeat(5000));
    let (ac, log) = flux_testlog::logged(|| tab(Some(dir.path()), &line, "").unwrap());
    assert!(!ac.active());
    let said = flux_testlog::at(&log, log::Level::Warn);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("cannot be looked at"), "{said:?}");
}
