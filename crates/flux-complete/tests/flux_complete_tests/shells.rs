// A name taken, run by zsh as a person at a prompt has it: its history on,
// and no comments. The names hold `cmd`, which leaves a file if it runs.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use flux_complete::{Kind, asked};
use flux_testdir::Scratch;

use crate::helpers::{around, ask, at, line, numbers, one};

const ZSH: &str = "/bin/zsh";
// The second is there for a `!` to call back.
const BEFORE: &str = "cmd() { : > $HOME/ran }; p() { printf '<%s>' \"$@\"; print }\n: \";cmd;\"\n";

// Each is a file's name, and all but the first few would do something.
const NAMES: [&str; 26] = [
    "f",
    "f o",
    "fé",
    "f;cmd",
    "f$(cmd)",
    "f`cmd`",
    "f\\`cmd\\`",
    "f\\;cmd",
    "f';cmd;'",
    "f\";cmd;\"",
    "f'\";cmd;\"'",
    "f\"$(cmd)\"",
    "f|cmd&cmd",
    "f&&cmd",
    "f <(cmd)",
    "f (cmd)",
    "f*(e:cmd:)",
    "f=(cmd)",
    "f!!",
    "f!:",
    "f!\"",
    "f^a^b",
    "f #;cmd",
    "f${(e):-$(cmd)}",
    "f{a,b}",
    "f\\",
];

fn is_there() -> bool {
    Path::new(ZSH).exists()
}

struct Ran {
    printed: String,
    // It leaves a file.
    cmd: bool,
    // No line of it that zsh could not read ran at all.
    was_refused: bool,
}

fn run(typed: &str) -> Ran {
    let scratch = Scratch::for_this_test(&[]);
    let runs = scratch.path().join("runs");
    fs::create_dir_all(&runs).expect("a folder");
    let mut zsh = Command::new(ZSH)
        .args(["-f", "-i", "-s"])
        .env_clear()
        .env("LC_ALL", "en_US.UTF-8")
        .env("HOME", scratch.path())
        // Nothing but its own commands is to be found.
        .env("PATH", "/nonexistent")
        .current_dir(&runs)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("zsh runs");
    let mut input = zsh.stdin.take().expect("a pipe");
    // One that has ended early reads no more.
    let _ended = input.write_all(format!("{BEFORE}{typed}\n").as_bytes());
    drop(input);
    let output = zsh.wait_with_output().expect("zsh ends");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ran {
        printed: text(&output.stdout),
        cmd: scratch.path().join("ran").exists(),
        was_refused: text(&output.stderr).contains("parse error"),
    }
}

fn with(marked: &str, name: &str) -> String {
    let (mut line, _) = line(marked);
    let edit = at(marked).takes(&one(name, Kind::File));
    line.replace_range(edit.over, &edit.text);
    line
}

#[test]
fn a_name_is_what_zsh_reads_wherever_one_is_offered() {
    if !is_there() {
        return;
    }
    // What is around the name in what is printed.
    for (place, before, past) in [
        ("p f|", "<", ">"),
        ("p \"f|", "<", ">"),
        ("p 'f|", "<", ">"),
        ("p $'f|", "<", ">"),
        ("p \"f|\" x", "<", "><x>"),
        ("p 'f|' x", "<", "><x>"),
        ("p a/f|", "<a/", ">"),
        ("p \"a b\"/'f|", "<a b/", ">"),
        ("p 'a/'f| x", "<a/", "><x>"),
        ("p \"$(p f|)\"", "<<", ">>"),
        ("p \"$(p \"f|\")\"", "<<", ">>"),
        ("p a\\!b 'c!d' ! f|", "<a!b><c!d><!><", ">"),
        ("p `p a` $((1<<2)) f|", "<<a>><4><", ">"),
        ("p `p 'a b'` f|", "<<a><b>><", ">"),
        ("if true; then p f|; fi", "<", ">"),
        ("p f| ; : 'x'", "<", ">"),
        ("p a \\\n f|", "<a><", ">"),
        ("p '#' f|\n: # it", "<#><", ">"),
        ("p f|\\\n", "<", ">"),
    ] {
        let lines: Vec<String> = NAMES.iter().map(|name| with(place, name)).collect();
        let wanted = NAMES.map(|name| format!("{before}{name}{past}\n")).concat();
        let ran = run(&lines.join("\n"));
        assert!(!ran.cmd, "{place:?} ran a name");
        assert_eq!(ran.printed, wanted, "{place:?}");
    }
}

#[test]
fn a_name_that_starts_as_no_other_is_only_a_name_too() {
    if !is_there() {
        return;
    }
    let names = [
        "+!cmd", "-x;cmd", "~cmd", "=cmd", "#;cmd", "!!", "^a^b", "(cmd)",
    ];
    let lines = names.map(|name| with("p |", name));
    let ran = run(&lines.join("\n"));
    assert!(!ran.cmd);
    assert_eq!(
        ran.printed,
        "<./+!cmd>\n<./-x;cmd>\n<~cmd>\n<=cmd>\n<#;cmd>\n<!!>\n<^a^b>\n<(cmd)>\n"
    );
}

// So the tests here would see it.
#[test]
fn where_nothing_is_offered_a_name_would_have_run() {
    if !is_there() {
        return;
    }
    for (place, as_it_was_written) in [
        ("p `p f|`", "p `p f\\`cmd\\``"),
        ("p `p f|`", "p `p f\\\\\\;cmd`"),
        ("p f\\|;cmd", "p foo.txt;cmd"),
        ("p \"f\\|$(cmd)\"", "p \"foo.txt$(cmd)\""),
        ("p a # it's\np 'f|", "p a # it's\np 'f;cmd;'\\'''"),
        ("p a !\" f|", "p a !\" f;cmd;\"\n: \""),
        ("p ${a:-\"}\"} f|", "p ${a:-\"}\"} f;cmd"),
        ("p \"f| ;cmd", "p \"foo.txt\" ;cmd"),
    ] {
        assert!(ask(place).is_err(), "{place:?}");
        assert!(run(as_it_was_written).cmd, "{as_it_was_written:?}");
    }
}

// Each line is run as it is and with a name put in: what did not run before
// is not to run after.
#[test]
fn no_name_makes_anything_run_in_whatever_is_typed() {
    if !is_there() {
        return;
    }
    let mut next = numbers(0x1234_5678_9abc_def1);
    let mut count = 0_usize;
    while count < 600 {
        let (before, past) = anything(&mut next);
        let typed = format!("{before}{past}");
        let Ok(asked) = asked(&typed, before.len(), &around()) else {
            continue;
        };
        let name = NAMES[next(NAMES.len())];
        let edit = asked
            .slash()
            .unwrap_or_else(|| asked.takes(&one(name, Kind::File)));
        let mut taken = typed.clone();
        taken.replace_range(edit.over.clone(), &edit.text);
        count += 1;
        if !run(&taken).cmd {
            continue;
        }
        // What is typed past the caret may run by itself, or once the line
        // is whole, as `p >;cmd` is with any name after its sign.
        let as_typed = run(&typed);
        let whole = format!("{before}f{past}");
        assert!(
            as_typed.cmd || (as_typed.was_refused && run(&whole).cmd),
            "{typed:?} became {taken:?}, and ran"
        );
    }
}

// What is before the caret, and what is past it.
fn anything(next: &mut impl FnMut(usize) -> usize) -> (String, String) {
    const PARTS: [&str; 40] = [
        " ",
        " ",
        " ",
        " ",
        "f",
        "f",
        "x",
        "'",
        "'",
        "\"",
        "\"",
        "\\",
        "$",
        "$(",
        "p ",
        ")",
        "(",
        "`",
        "`",
        "{",
        "}",
        "${",
        "$((",
        "))",
        "<(",
        ">",
        "<<E\n",
        "E\n",
        "|",
        "&",
        ";",
        "\n",
        "#",
        "!",
        "=",
        "$'",
        "a\\!b",
        "^",
        "$[",
        "case x in x) ",
    ];
    const PAST: [&str; 12] = [
        "", "", "f", "'", "\"", " ", ";cmd", "$(cmd)", "`cmd`", " '", ")", "\n",
    ];
    let before: String = (0..next(9)).map(|_| PARTS[next(PARTS.len())]).collect();
    let past = (0..next(4)).map(|_| PAST[next(PAST.len())]).collect();
    (format!("p {before}"), past)
}
