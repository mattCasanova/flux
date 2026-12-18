//! Tests of which command a word is an argument of, and of variables
//! that name no folder.

use super::typed::{names, tab, taken};
use super::*;

/// The command and the start of the word to complete at the end of
/// `line`.
fn found(line: &str) -> Option<(String, usize)> {
    Autocomplete::should_trigger(line, line.len()).map(|token| (token.command, token.start))
}

/// Each line's command and word start, as [`found`], are those given.
fn each_found(cases: &[(&str, Option<(&str, usize)>)]) {
    for &(line, wanted) in cases {
        let got = found(line);
        assert_eq!(
            got.as_ref().map(|(c, s)| (c.as_str(), *s)),
            wanted,
            "{line:?}"
        );
    }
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
        ("echo 'a; ls' fo", Some(("echo", 13))),
        ("echo \"a | ls\" fo", Some(("echo", 14))),
        ("echo a\\; ls fo", Some(("echo", 12))),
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
        // A `(` starts a command and a `)` ends one, with no blank
        // or `&&` to say so.
        ("echo (ls sr", Some(("ls", 9))),
        ("(cd /tmp) ls sr", Some(("ls", 13))),
        ("(cd /tmp)ls sr", Some(("ls", 12))),
        ("ls a(cd sr", Some(("cd", 8))),
        // A backslash before a line break joins the lines: the
        // break ends no command and no word.
        ("ls \\\nsr", Some(("ls", 5))),
        ("ls -l \\\n  sr", Some(("ls", 10))),
        ("ls s\\\nr", Some(("ls", 3))),
        // A `#` is a character like any other: whether it starts a
        // comment is the shell's to say, and differs among them.
        ("ls #h", Some(("ls", 3))),
        ("ls x #fo", Some(("ls", 5))),
        ("ls a#b", Some(("ls", 3))),
    ];
    each_found(&cases);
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
        // An option that takes a value is passed over with it.
        ("sudo -u root ls /tm", Some(("ls", 16))),
        ("sudo -n -g wheel -u root ls /tm", Some(("ls", 28))),
        ("env -u HOME -C /tmp cat fo", Some(("cat", 24))),
        ("time -o out -f %e ls sr", Some(("ls", 21))),
        ("sudo -u ls /tm", None),
        ("sudo -u", None),
        // The value belongs to the wrapper that takes it: `-u` is
        // not one of `time`'s, nor `-o` one of `sudo`'s.
        ("time -u ls sr", Some(("ls", 11))),
        ("sudo -o ls /tm", Some(("ls", 11))),
        ("nohup -u ls sr", Some(("ls", 12))),
        ("_A=1 ls /tm", Some(("ls", 8))),
        // Not a name a variable can have: the word is the command.
        ("1x=2 ls /tm", Some(("1x=2", 8))),
        ("./a=b ls /tm", Some(("./a=b", 9))),
        ("=b ls /tm", Some(("=b", 6))),
        // Still on the way to a command.
        ("sudo l", None),
        ("sudo ", None),
        ("X=1 ", None),
        ("sudo -", None),
        // A wrapper's command, whatever it is.
        ("sudo echo fo", Some(("echo", 10))),
    ];
    each_found(&cases);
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
        // Only a space, a tab and a line break end a word: another
        // blank (here a no-break space, then a wide one) is a
        // character of it.
        ("ls a\u{a0}b", 3),
        ("ls a\u{3000}b", 3),
        ("ls\ta b", 5),
        ("ls \"a\\\" b", 3),
        ("ls x ", 5),
    ];
    for (line, start) in cases {
        assert_eq!(found(line), Some(("ls".to_string(), start)), "{line:?}");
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

/// What quoting takes off when the word is read: `\$` in double
/// quotes is a dollar and no variable; a backslash in single quotes
/// is a backslash; a backslash before a line break is nothing.
#[test]
fn quoting_is_taken_off_as_the_shell_takes_it_off() {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["$FLUX_T/dollar", "a\\b/slash", "ab/joined", "a\"b/quote"] {
        fs::create_dir_all(dir.path().join(folder)).unwrap();
    }
    for (line, wanted) in [
        ("ls \"\\$FLUX_T\"/", "dollar"),
        ("ls \\$FLUX_T/", "dollar"),
        ("ls 'a\\b'/", "slash"),
        ("ls \"a\\\\b\"/", "slash"),
        ("ls a\\\\b/", "slash"),
        ("ls \"a\\\nb\"/", "joined"),
        ("ls a\\\nb/", "joined"),
        ("ls \"a\\\"b\"/", "quote"),
    ] {
        let ac = tab(Some(dir.path()), line, "/nowhere").unwrap();
        assert_eq!(names(&ac), [wanted], "{line:?}");
    }
}
