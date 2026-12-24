// What is read and what is written, checked by the shells themselves.

use std::fs;
use std::path::Path;
use std::process::Command;

use flux_testdir::Scratch;
use flux_words::{Quote, Quotes, TokenKind, tokens, written};

use crate::helpers::{numbers, words};

// `sh` always, and the others where the machine has them, each without the
// person's own setup.
const SHELLS: [(&str, &[&str]); 5] = [
    ("/bin/sh", &["-c"]),
    ("/bin/zsh", &["-f", "-c"]),
    ("/bin/bash", &["--norc", "--noprofile", "-c"]),
    ("/opt/homebrew/bin/fish", &["--no-config", "-c"]),
    ("/usr/bin/fish", &["--no-config", "-c"]),
];

fn is_fish(shell: &str) -> bool {
    shell.ends_with("fish")
}

fn shells() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
    let there = |(shell, _): &(&str, _)| *shell == "/bin/sh" || Path::new(shell).exists();
    SHELLS.into_iter().filter(there)
}

// A shell runs in a folder of its own, which a line written wrongly could
// make a file in. Its home is another: fish makes its own files there.
struct Folders {
    scratch: Scratch,
}

impl Folders {
    fn new() -> Self {
        let scratch = Scratch::for_this_test(&[]);
        for folder in ["runs", "home"] {
            fs::create_dir_all(scratch.path().join(folder)).expect("a folder");
        }
        Self { scratch }
    }

    fn is_as_it_was(&self) -> bool {
        let mut entries = fs::read_dir(self.scratch.path().join("runs")).expect("it is there");
        entries.next().is_none()
    }
}

// None where the shell refuses the line.
fn read_by(shell: (&str, &[&str]), line: &str, folders: &Folders) -> Option<Vec<String>> {
    let folder = |name| folders.scratch.path().join(name);
    let ran = Command::new(shell.0)
        .args(shell.1)
        .arg(line)
        .env_clear()
        .env("LC_ALL", "en_US.UTF-8")
        .env("HOME", folder("home"))
        .current_dir(folder("runs"))
        .output()
        .expect("the shell runs");
    let text = String::from_utf8(ran.stdout).expect("text");
    let read = text.split_terminator('\0').map(str::to_owned).collect();
    ran.status.success().then_some(read)
}

// Most of its characters are ones a shell acts on.
fn nasty_name(next: &mut impl FnMut(usize) -> usize) -> String {
    const PARTS: [&str; 42] = [
        " ",
        "'",
        "\"",
        "$",
        "`",
        "\\",
        "!",
        "*",
        "?",
        "~",
        "#",
        ";",
        "&",
        "|",
        "(",
        ")",
        "<",
        ">",
        "=",
        "[",
        "]",
        "{",
        "}",
        "^",
        "-",
        ".",
        ",",
        ":",
        "@",
        "%",
        "+",
        "a",
        "B",
        "7",
        "_",
        "é",
        "e\u{301}",
        "日",
        "か\u{3099}",
        "🙂",
        "$HOME",
        "$(id)",
    ];
    let count = next(6) + 1;
    (0..count).map(|_| PARTS[next(PARTS.len())]).collect()
}

#[test]
fn every_shell_reads_a_name_written_as_that_name() {
    let folders = Folders::new();
    let mut next = numbers(0x2545_f491_4f6c_dd1d);
    let mut count = 0_usize;
    for within in [Quote::None, Quote::Single, Quote::Double, Quote::Dollar] {
        for _ in 0..25_u8 {
            let names: Vec<String> = (0..200_u8).map(|_| nasty_name(&mut next)).collect();
            let quotes = Quotes {
                within,
                ..Quotes::default()
            };
            let typed: Vec<String> = names.iter().map(|name| written(name, quotes)).collect();
            let line = format!("printf '%s\\0' {}", typed.join(" "));
            for shell in shells() {
                // What fish has none of, and `sh` need not have.
                if within == Quote::Dollar && (is_fish(shell.0) || shell.0 == "/bin/sh") {
                    continue;
                }
                let read = read_by(shell, &line, &folders);
                assert_eq!(read.as_ref(), Some(&names), "{} read {line}", shell.0);
            }
            count += names.len();
            // And Flux itself does.
            assert_eq!(words(&line)[2..], names, "{line}");
        }
    }
    assert_eq!(count, 20_000);
    assert!(folders.is_as_it_was(), "a name written wrongly made a file");
}

// Of quotes, blanks and comments, on several lines, and nothing that runs.
#[test]
fn a_line_is_read_in_the_words_that_sh_reads_it_in() {
    const PARTS: [&str; 14] = [
        " ", " ", "'", "'", "\"", "\"", "\\", "\\\n", "a", "b", "é", "#", "\t", "=",
    ];
    let folders = Folders::new();
    let mut next = numbers(0x1234_5678_9abc_def1);
    let mut compared = 0_usize;
    while compared < 60 {
        let mut lines = Vec::new();
        while lines.len() < 50 {
            let line: String = (0..=next(12)).map(|_| PARTS[next(PARTS.len())]).collect();
            // One half typed is no line to a shell, and a second one is
            // another command.
            let is_no_line = tokens(&line).iter().any(|token| match &token.kind {
                TokenKind::Word(word) => word.open != Quote::None,
                TokenKind::LineEnd => true,
                _ => false,
            });
            if !is_no_line && !line.ends_with('\\') {
                lines.push(format!("printf '%s\\0' . {line}"));
            }
        }
        let all = lines.join("\n");
        let mut ours = Vec::new();
        for line in &lines {
            ours.extend(words(line).into_iter().skip(2));
        }
        let read = read_by(SHELLS[0], &all, &folders);
        assert_eq!(read, Some(ours), "sh read {all:?}");
        compared += 1;
    }
    assert!(folders.is_as_it_was());
}
