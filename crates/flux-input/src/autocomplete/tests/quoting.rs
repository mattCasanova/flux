//! Tests of a name written back so that the shell reads it as that
//! name: escaped, or inside the quote the user opened.

use super::typed::{names, tab, taken};
use super::*;

/// A folder holding the files `names`.
fn files(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        fs::write(dir.path().join(name), "").unwrap();
    }
    dir
}

/// The line after Tab at the end of `line`, typed in `dir`, when one
/// entry is offered.
fn completed(dir: &Path, line: &str) -> String {
    let ac = tab(Some(dir), line, "").unwrap();
    assert_eq!(
        ac.visible_len(),
        1,
        "{line:?}: {:?}",
        ac.visible_candidates()
    );
    taken(&ac, line)
}

/// With no quote open, every character the shell would act on has a
/// backslash before it: a name is one word and runs nothing.
#[test]
fn a_name_is_escaped_where_no_quote_is_open() {
    let cases = [
        ("My file.txt", "cat My", "cat My\\ file.txt"),
        ("; rm -rf ~", "cat ", "cat \\;\\ rm\\ -rf\\ \\~"),
        ("$(x)", "cat ", "cat \\$\\(x\\)"),
        ("a`b`", "cat a", "cat a\\`b\\`"),
        ("it's", "cat it", "cat it\\'s"),
        ("say \"hi\"", "cat say", "cat say\\ \\\"hi\\\""),
        ("a!b", "cat a", "cat a\\!b"),
        ("a*b?[c]", "cat a", "cat a\\*b\\?\\[c\\]"),
        ("a&b|c<d>e", "cat a", "cat a\\&b\\|c\\<d\\>e"),
        ("#tag", "cat ", "cat \\#tag"),
        ("#tag", "cat #t", "cat \\#tag"),
        ("a=b^c{d}e", "cat a", "cat a\\=b\\^c\\{d\\}e"),
        ("{a,b}", "cat ", "cat \\{a,b\\}"),
        ("=x", "cat ", "cat \\=x"),
        ("back\\slash", "cat back", "cat back\\\\slash"),
        ("a-dash_.,:@%+", "cat a", "cat a-dash_.,:@%+"),
        ("日本語 é.txt", "cat 日", "cat 日本語\\ é.txt"),
        // Not a letter, in any alphabet: escaped like the rest.
        ("a🙂b…c", "cat a", "cat a\\🙂b\\…c"),
    ];
    for (name, line, wanted) in cases {
        let dir = files(&[name]);
        assert_eq!(completed(dir.path(), line), wanted, "{name:?}");
    }
}

/// A name that starts with a dash, at the start of its word, would
/// be read as an option (`rm` and a file called `-rf`): it is
/// written after `./`, in or out of quotes. After a folder it is as
/// it is.
#[test]
fn a_name_that_starts_with_a_dash_is_written_after_dot_slash() {
    let dir = files(&["-rf"]);
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/-x"), "").unwrap();
    for (line, wanted) in [
        ("rm -", "rm ./-rf"),
        ("rm -r", "rm ./-rf"),
        ("rm \"-", "rm \"./-rf\""),
        ("rm '-", "rm './-rf'"),
        ("rm sub/", "rm sub/-x"),
        ("rm ./-", "rm ./-rf"),
    ] {
        assert_eq!(completed(dir.path(), line), wanted, "{line:?}");
    }
}

/// Inside the quote the user opened, the name is written as that
/// quote needs, and the quote is closed after a file. `!` is written
/// outside double quotes, where no shell reads it as history.
#[test]
fn a_name_is_written_as_the_open_quote_needs() {
    let cases = [
        ("My file.txt", "cat \"My f", "cat \"My file.txt\""),
        ("My file.txt", "cat 'My f", "cat 'My file.txt'"),
        ("a$b\"c`d\\e", "cat \"a", "cat \"a\\$b\\\"c\\`d\\\\e\""),
        ("a$b\"c`d\\e", "cat 'a", "cat 'a$b\"c`d\\e'"),
        ("it's", "cat 'it", "cat 'it'\\''s'"),
        ("it's", "cat \"it", "cat \"it's\""),
        ("a!b", "cat \"a", "cat \"a\"\\!\"b\""),
        ("a!b", "cat 'a", "cat 'a!b'"),
        // What was typed of the name is written afresh with the rest.
        ("My file.txt", "cat My\\ f", "cat My\\ file.txt"),
        ("My file.txt", "cat M\"y f", "cat \"My file.txt\""),
    ];
    for (name, line, wanted) in cases {
        let dir = files(&[name]);
        assert_eq!(completed(dir.path(), line), wanted, "{line:?}");
    }
}

/// A folder leaves the quote open, to go on typing in; what was
/// typed before the last part is kept byte for byte, its quotes and
/// backslashes too.
#[test]
fn a_folder_leaves_the_quote_open_and_the_typed_path_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("My Docs/in ner")).unwrap();
    fs::write(dir.path().join("My Docs/a file"), "").unwrap();
    let cases = [
        ("ls My\\ Do", "ls My\\ Docs/"),
        ("ls \"My Do", "ls \"My Docs/"),
        ("ls 'My Do", "ls 'My Docs/"),
        ("ls My\\ Docs/i", "ls My\\ Docs/in\\ ner/"),
        ("ls \"My Docs/i", "ls \"My Docs/in ner/"),
        ("ls 'My Docs/i", "ls 'My Docs/in ner/"),
        ("ls \"My Docs/a", "ls \"My Docs/a file\""),
        ("ls 'My Docs'/a", "ls 'My Docs'/a\\ file"),
        ("ls \"My Docs\"/i", "ls \"My Docs\"/in\\ ner/"),
        ("ls M'y D'ocs/a", "ls M'y D'ocs/a\\ file"),
        // An escaped slash is a slash.
        ("ls My\\ Docs\\/i", "ls My\\ Docs\\/in\\ ner/"),
        ("ls 'My Docs/'i", "ls 'My Docs/in ner/'"),
        // The quote was closed inside the last part: it is closed.
        ("ls \"My Docs/\"i", "ls \"My Docs/in ner/\""),
    ];
    for (line, wanted) in cases {
        assert_eq!(completed(dir.path(), line), wanted, "{line:?}");
    }
}

/// A name with a line break or another control character, or one
/// that is not text, is not offered: no line typed could be shown
/// or trusted. They are counted and the count logged, once.
#[cfg(unix)]
#[test]
fn names_that_cannot_be_typed_are_left_out_and_counted() {
    use std::os::unix::ffi::OsStrExt as _;
    let dir = files(&["plain", "line\nbreak", "tab\there", "bell\u{7}"]);
    // A disk that takes only text as a name (APFS) refuses this one.
    let not_text = std::ffi::OsStr::from_bytes(b"bad\xff");
    let left_out = 3 + usize::from(fs::write(dir.path().join(not_text), "").is_ok());
    let (ac, log) = flux_testlog::logged(|| tab(Some(dir.path()), "cat ", "").unwrap());
    assert_eq!(names(&ac), ["plain"]);
    let said = flux_testlog::at(&log, log::Level::Info);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with(&format!("{left_out} names ")),
        "{said:?}"
    );
}

/// The shells the written lines are read back by: `sh` always, and
/// `zsh` and `bash` where the machine has them, each started without
/// the user's own setup.
#[cfg(unix)]
fn shells() -> Vec<(&'static str, &'static [&'static str])> {
    let all: [(&str, &[&str]); 3] = [
        ("/bin/sh", &["-c"]),
        ("/bin/zsh", &["-f", "-c"]),
        ("/bin/bash", &["--norc", "--noprofile", "-c"]),
    ];
    all.into_iter()
        .filter(|(shell, _)| *shell == "/bin/sh" || Path::new(shell).exists())
        .collect()
}

/// What each shell reads each of `args` as: one word each if they
/// are written rightly. The shell runs in `scratch`, an empty folder
/// of its own: a line written wrongly may make a file.
#[cfg(unix)]
fn read_by_shells(args: &[String], scratch: &Path) -> Vec<(&'static str, Vec<String>)> {
    let script = format!("printf '%s\\0' {}", args.join(" "));
    shells()
        .into_iter()
        .map(|(shell, options)| {
            let out = std::process::Command::new(shell)
                .args(options)
                .arg(&script)
                .current_dir(scratch)
                .output()
                .unwrap();
            assert!(out.status.success(), "{shell} refused: {script:?}");
            let text = String::from_utf8(out.stdout).unwrap();
            let read = text.split_terminator('\0').map(str::to_string).collect();
            (shell, read)
        })
        .collect()
}

/// Each shell reads `lines`, written as arguments, as `wanted`: one
/// word each. It runs in a scratch folder of its own, which a line
/// written wrongly could make a file in; none may.
#[cfg(unix)]
pub(super) fn every_shell_reads(lines: &[String], wanted: &[String]) {
    let scratch = tempfile::tempdir().unwrap();
    for (shell, read) in read_by_shells(lines, scratch.path()) {
        assert_eq!(read, wanted, "{shell} read: {lines:?}");
    }
    let left: Vec<_> = fs::read_dir(scratch.path()).unwrap().collect();
    assert!(left.is_empty(), "a line made a file: {left:?}");
}

/// A name of one to six characters, most of them ones a shell acts
/// on, from the generator's next numbers.
#[cfg(unix)]
fn nasty_name(next: &mut impl FnMut() -> usize) -> String {
    const PARTS: [&str; 40] = [
        " ", "'", "\"", "$", "`", "\\", "!", "*", "?", "~", "#", ";", "&", "|", "(", ")", "<", ">",
        "=", "[", "]", "{", "}", "^", "-", ".", ",", ":", "@", "%", "+", "a", "B", "7", "_", "é",
        "日", "🙂", "$HOME", "$(id)",
    ];
    let name: String = (0..=next() % 6)
        .map(|_| PARTS[next() % PARTS.len()])
        .collect();
    // `.` and `..` are not names of entries.
    if name.chars().all(|c| c == '.') {
        format!("{name}x")
    } else {
        name
    }
}

/// One case: `name`, a `folder` or a file, completed after `ls` with
/// the quote `open` and the folder `inside` typed before it. The
/// argument as it is written, and what a shell must read it as.
#[cfg(unix)]
fn one_case(dir: &Path, name: &str, folder: bool, typed: (&str, &str)) -> (String, String) {
    let (inside, open) = typed;
    // With no quote open the folder's blank is escaped.
    let folder_typed = if open.is_empty() {
        inside.replace(' ', "\\ ")
    } else {
        inside.to_string()
    };
    let typed = format!("ls {open}{folder_typed}");
    let mut ac = tab(Some(dir), &typed, "").unwrap();
    let row = ac.visible_candidates().iter().position(|c| c.name == name);
    let row = row.unwrap_or_else(|| panic!("{name:?} is not offered after {typed:?}"));
    assert!(ac.select(row), "{name:?}");
    let line = taken(&ac, &typed);
    // A folder leaves the quote open: close it, as the user will.
    let closes = if folder { open } else { "" };
    let written = format!("{}{closes}", line.strip_prefix("ls ").unwrap());
    // A name that starts its word with a dash is written after `./`.
    let guard = if inside.is_empty() && name.starts_with('-') {
        "./"
    } else {
        ""
    };
    let slash = if folder { "/" } else { "" };
    (written, format!("{guard}{inside}{name}{slash}"))
}

/// For 20,000 generated names, typed part-way in each kind of quote
/// and at the top or inside a folder with a blank in its name: the
/// line after Tab, given to `sh`, `zsh` and `bash`, is read by each
/// as exactly that name (after `./` where it starts with a dash).
#[cfg(unix)]
#[test]
fn sh_reads_a_completed_name_as_that_name() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % 1_000_003).unwrap()
    };
    let mut cases = 0;
    for _ in 0..250 {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("in dir")).unwrap();
        let (mut lines, mut wanted) = (Vec::new(), Vec::new());
        let mut made = std::collections::HashSet::new();
        while made.len() < 20 {
            let name = nasty_name(&mut next);
            // Once each; and not `in dir` itself.
            if !made.insert(name.to_lowercase()) {
                continue;
            }
            let folder = next() % 3 == 0;
            for inside in ["", "in dir/"] {
                let at = dir.path().join(inside).join(&name);
                if folder {
                    fs::create_dir_all(&at).unwrap();
                } else {
                    fs::write(&at, "").unwrap();
                }
                for open in ["", "\"", "'"] {
                    let (written, read_as) = one_case(dir.path(), &name, folder, (inside, open));
                    lines.push(written);
                    wanted.push(read_as);
                }
            }
        }
        cases += lines.len();
        every_shell_reads(&lines, &wanted);
    }
    assert!(cases >= 20_000, "{cases} cases");
}
