//! Tests of the parts a command line is split into.

use super::*;
use Kind::*;

/// The parts of `line`. A split that goes round for ever would hang
/// the whole run (and fill memory with parts), so it is given five
/// seconds on a thread of its own and then the test fails.
fn parts_in_time(line: &str) -> Vec<Part> {
    let (done, wait) = std::sync::mpsc::channel();
    let owned = line.to_string();
    drop(std::thread::spawn(move || done.send(parts(&owned))));
    wait.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or_else(|e| panic!("splitting {line:?} did not end, or panicked: {e}"))
}

/// The parts of `line` as (text, kind).
fn split(line: &str) -> Vec<(std::string::String, Kind)> {
    let chars: Vec<char> = line.chars().collect();
    parts_in_time(line)
        .into_iter()
        .map(|part| (chars[part.start..part.end].iter().collect(), part.kind))
        .collect()
}

fn expect(line: &str, wanted: &[(&str, Kind)]) {
    let got = split(line);
    let wanted: Vec<(std::string::String, Kind)> = wanted
        .iter()
        .map(|(text, kind)| (text.to_string(), *kind))
        .collect();
    assert_eq!(got, wanted, "{line:?}");
}

#[test]
fn a_command_its_options_and_arguments() {
    expect(
        "git commit -m 'a b' --amend src/main.rs",
        &[
            ("git", Command),
            ("commit", Argument),
            ("-m", Option),
            ("'a b'", String),
            ("--amend", Option),
            ("src/main.rs", Argument),
        ],
    );
    expect("  ls  ", &[("ls", Command)]);
    expect("", &[]);
}

#[test]
fn the_word_after_a_joining_sign_is_a_command_again() {
    expect(
        "cat x | grep -i y && echo ok; ls",
        &[
            ("cat", Command),
            ("x", Argument),
            ("|", Operator),
            ("grep", Command),
            ("-i", Option),
            ("y", Argument),
            ("&&", Operator),
            ("echo", Command),
            ("ok", Argument),
            (";", Operator),
            ("ls", Command),
        ],
    );
    // After a redirect comes a file, not a command.
    expect(
        "make 2> err.log",
        &[
            ("make", Command),
            ("2", Argument),
            (">", Operator),
            ("err.log", Argument),
        ],
    );
    expect("a\nb", &[("a", Command), ("b", Command)]);
}

#[test]
fn words_before_the_real_command() {
    expect(
        "FOO=1 BAR='x y' sudo env ls -l",
        &[
            ("FOO=1", Plain),
            ("BAR=", Plain),
            ("'x y'", String),
            ("sudo", Command),
            ("env", Command),
            ("ls", Command),
            ("-l", Option),
        ],
    );
    // An option of `sudo`'s own: which word is the command is
    // not known, and none is claimed.
    expect(
        "sudo -u me ls",
        &[
            ("sudo", Command),
            ("-u", Option),
            ("me", Argument),
            ("ls", Argument),
        ],
    );
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "`${x:-1}` is shell syntax under test, not a format string"
)]
fn strings_variables_and_comments() {
    expect(
        r#"echo "a $HOME b" ${x:-1}/bin $? # done | not"#,
        &[
            ("echo", Command),
            (r#""a $HOME b""#, String),
            ("${x:-1}", Variable),
            ("/bin", Plain),
            ("$?", Variable),
            ("# done | not", Comment),
        ],
    );
    // An open quote runs to the end; a guarded quote does not close.
    expect(
        r#"echo "a \" b"#,
        &[("echo", Command), (r#""a \" b"#, String)],
    );
    expect("echo 'open", &[("echo", Command), ("'open", String)]);
    expect(r"ls a\ b", &[("ls", Command), (r"a\ b", Argument)]);
    // What is inside `$(` is a command line of its own.
    expect(
        "echo $(date +%s)",
        &[
            ("echo", Command),
            ("$", Variable),
            ("(", Operator),
            ("date", Command),
            ("+%s", Argument),
            (")", Operator),
        ],
    );
}

/// The words a line claims are commands.
fn commands(line: &str) -> Vec<std::string::String> {
    split(line)
        .into_iter()
        .filter(|(_, kind)| *kind == Command)
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn what_is_not_a_command_is_not_claimed_as_one() {
    // Arrays, arithmetic, other assignments, a function made.
    assert_eq!(commands("a=(1 2 3)"), [""; 0]);
    assert_eq!(commands("echo $((1+2))"), ["echo"]);
    assert_eq!(commands("((x++))"), [""; 0]);
    assert_eq!(commands("x+=1 arr[2]=y ls"), ["ls"]);
    assert_eq!(commands("foo() { ls }"), ["{", "ls"]);
    assert_eq!(
        commands("if true; then ls; else pwd; fi"),
        ["if", "true", "then", "ls", "else", "pwd", "fi"]
    );
    // Groups of commands still are.
    assert_eq!(commands("(cd x && make)"), ["cd", "make"]);
    assert_eq!(commands("echo $(date) <(sort a)"), ["echo", "date", "sort"]);
    // The text of a here-document is not commands.
    assert_eq!(commands("cat <<EOF\nhello world\nEOF"), ["cat"]);
    assert_eq!(commands("cat <<<x\nls"), ["cat", "ls"]);
}

#[test]
fn positions_are_in_characters_and_nothing_overlaps() {
    let line = "écho 'ünï' | wc -l # ✓";
    let found = parts_in_time(line);
    assert_eq!((found[0].start, found[0].end), (0, 4));
    assert_eq!((found[1].start, found[1].end), (5, 10));
    let count = line.chars().count();
    let mut at = 0;
    for part in &found {
        assert!(part.start >= at && part.end > part.start && part.end <= count);
        at = part.end;
    }
}

#[test]
fn odd_ends_do_not_panic() {
    for line in [
        "\\", "$", "${", "\"", "'", "a\\", "$(", "|", ">>", "a=", "=a", "-",
    ] {
        let found = parts_in_time(line);
        let count = line.chars().count();
        assert!(found.iter().all(|part| part.end <= count), "{line:?}");
    }
}

/// A comment ends where its line does, wherever on the line it
/// starts; the next line is a command again.
#[test]
fn a_comment_ends_at_the_end_of_its_line() {
    expect(
        "ls # c | d\npwd -P # e",
        &[
            ("ls", Command),
            ("# c | d", Comment),
            ("pwd", Command),
            ("-P", Option),
            ("# e", Comment),
        ],
    );
}

/// A variable's name is letters, digits and `_`; a `$` on its own is
/// a word like another, and the word after it is no command.
#[test]
fn a_variable_runs_to_the_end_of_its_name() {
    expect(
        "echo $HOME_1/x",
        &[("echo", Command), ("$HOME_1", Variable), ("/x", Plain)],
    );
    expect("$ x", &[("$", Variable), ("x", Argument)]);
    expect("$/x y", &[("$", Variable), ("/x", Plain), ("y", Argument)]);
}

/// `NAME=value` needs a name: letters, digits and `_`, not starting
/// with a digit, with a whole `[index]` or none. Anything else with a
/// `=` in it is a command like another.
#[test]
fn only_a_name_before_the_equals_sign_makes_an_assignment() {
    let cases: [(&str, &[&str]); 8] = [
        ("a_b=1 ls", &["ls"]),
        ("_x9=1 ls", &["ls"]),
        ("arr[2]=y ls", &["ls"]),
        ("arr[2=y", &["arr[2=y"]),
        ("a-b=1", &["a-b=1"]),
        ("1a=2", &["1a=2"]),
        ("=a", &["=a"]),
        ("a.b=1 ls", &["a.b=1"]),
    ];
    for (line, wanted) in cases {
        assert_eq!(commands(line), wanted, "{line:?}");
    }
}

/// `(` after a space opens a group of commands, as it does at the
/// start of the line.
#[test]
fn a_bracket_after_a_space_opens_a_group_of_commands() {
    assert_eq!(commands("true && (cd x; make)"), ["true", "cd", "make"]);
    assert_eq!(commands("x=1; ( ls )"), ["ls"]);
}
