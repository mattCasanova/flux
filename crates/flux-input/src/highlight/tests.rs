//! Tests of the parts a command line is split into.

use super::*;
use Kind::*;

/// The parts of `line` as (text, kind).
fn split(line: &str) -> Vec<(std::string::String, Kind)> {
    let chars: Vec<char> = line.chars().collect();
    parts(line)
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
    let found = parts(line);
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
        let found = parts(line);
        let count = line.chars().count();
        assert!(found.iter().all(|part| part.end <= count), "{line:?}");
    }
}
