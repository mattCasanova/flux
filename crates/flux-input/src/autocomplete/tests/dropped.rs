//! Tests of a path typed at the cursor, as a file dropped on the
//! window is: read back by the shell as that path, closed in the
//! quote the user opened unless the user's own mark closes it, and
//! refused when it cannot be typed.

#[cfg(unix)]
use super::quoting::every_shell_reads;
use super::*;

const PHOTO: &str = "/tmp/my photo.png";

/// The text typed for `path` after `before`, with nothing after the
/// cursor.
fn typed(before: &str, path: &str) -> Result<String, Refusal> {
    path_as_typed(before, "", Path::new(path))
}

/// With no quote open, every character the shell would act on has a
/// backslash before it, `=` and a leading `~` among them: bare, zsh
/// reads `=date` as the path of the `date` program and every shell
/// reads `~` as the home folder. One space follows.
#[test]
fn a_path_is_escaped_where_no_quote_is_open_and_a_space_follows() {
    for (path, wanted) in [
        (PHOTO, "/tmp/my\\ photo.png "),
        ("=date", "\\=date "),
        ("~/notes", "\\~/notes "),
        ("/a/it's $x;(y)", "/a/it\\'s\\ \\$x\\;\\(y\\) "),
    ] {
        assert_eq!(typed("cat ", path).as_deref(), Ok(wanted), "{path:?}");
    }
}

/// Typed after no quote, an open single quote and an open double
/// quote, each path is read back by `sh`, `zsh -f` and `bash` as
/// exactly itself, in a scratch folder of their own.
#[cfg(unix)]
#[test]
fn every_shell_reads_a_typed_path_back_as_that_path() {
    let paths = [
        PHOTO,
        "=date",
        "~/notes",
        "/a/it's \"so\" $HOME `id` $(id) a\\b!.png",
    ];
    let (mut lines, mut wanted) = (Vec::new(), Vec::new());
    for path in paths {
        for open in ["", "'", "\""] {
            let text = typed(&format!("cat {open}"), path).unwrap();
            let word = text.strip_suffix(' ').unwrap();
            assert!(!word.ends_with(' '), "one space after {path:?}: {text:?}");
            // The quote the user opened, then what was typed.
            lines.push(format!("{open}{word}"));
            wanted.push(path.to_string());
        }
    }
    every_shell_reads(&lines, &wanted);
}

/// The quote open at the cursor is known where completion names no
/// word: in an assignment, after a `$(…)` has closed, before the
/// command's name. The path is written in it and the quote closed,
/// with no second opening mark.
#[test]
fn the_quote_the_user_opened_is_closed_where_completion_names_no_word() {
    for (before, wanted) in [
        ("FILE=\"", "/tmp/my photo.png\" "),
        ("echo \"$(date)\" \"", "/tmp/my photo.png\" "),
        ("sudo \"", "/tmp/my photo.png\" "),
        ("FILE='", "/tmp/my photo.png' "),
        ("cat \"", "/tmp/my photo.png\" "),
        // Closed again: nothing is open.
        ("echo \"$(date)\" ", "/tmp/my\\ photo.png "),
        ("FILE=\"a\" ", "/tmp/my\\ photo.png "),
        ("", "/tmp/my\\ photo.png "),
    ] {
        assert_eq!(typed(before, PHOTO).as_deref(), Ok(wanted), "{before:?}");
    }
    for gives_up in ["FILE=\"", "echo \"$(date)\" \"", "sudo \""] {
        assert_eq!(words::at_cursor(gives_up), None, "{gives_up:?}");
    }
}

/// A path that holds a line break, a carriage return, an escape, a
/// tab, DEL, a C1 control (U+009B is a CSI by itself) or another
/// control character is refused, in or out of a quote: each is a key
/// to whatever reads it.
#[test]
fn a_path_with_a_control_character_is_refused() {
    for path in [
        "/tmp/a\nid",
        "/tmp/a\rid",
        "/tmp/a\x1b[201~id",
        "/tmp/a\tb",
        "/tmp/bell\u{7}",
        "/tmp/a\x7fb",
        "/tmp/a\u{9b}201~b",
        "/tmp/a\u{85}b",
    ] {
        for before in ["cat ", "cat '", "cat \""] {
            assert_eq!(
                typed(before, path),
                Err(Refusal::Name),
                "{path:?} after {before:?}"
            );
        }
    }
}

/// A path that is not text is refused: it could not be typed, and a
/// stand-in for its bad bytes would name another file.
#[cfg(unix)]
#[test]
fn a_path_that_is_not_text_is_refused() {
    use std::os::unix::ffi::OsStrExt as _;
    let path = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/bad\xff.png"));
    assert_eq!(path_as_typed("cat ", "", path), Err(Refusal::Name));
}

/// After a backtick or `$'` the line is not read through, so which
/// quote is open is not known: a name of plain characters is typed
/// as it is, and any other is refused. On an ordinary line the same
/// names are typed as always.
#[test]
fn after_a_backtick_or_a_dollar_quote_only_a_plain_name_is_typed() {
    for before in [
        "echo $'a\\'b' ",
        "echo `cat ",
        "echo `date` \"",
        "x=$'\\t' ",
    ] {
        for path in ["x;id;'", "`id`", PHOTO] {
            assert_eq!(
                typed(before, path),
                Err(Refusal::Line),
                "{path:?} after {before:?}"
            );
        }
        assert_eq!(
            typed(before, "/tmp/a.png").as_deref(),
            Ok("/tmp/a.png "),
            "{before:?}"
        );
        assert_eq!(
            typed(before, "/tmp/a\nid"),
            Err(Refusal::Name),
            "{before:?}"
        );
    }
    for (path, wanted) in [
        ("x;id;'", "x\\;id\\;\\' "),
        ("`id`", "\\`id\\` "),
        ("/tmp/a.png", "/tmp/a.png "),
    ] {
        assert_eq!(typed("echo ", path).as_deref(), Ok(wanted), "{path:?}");
    }
}

/// When the user's own mark after the cursor closes the quote open at
/// it, the path goes in that quote with no mark or space of its own,
/// and the cursor stays before the user's mark. A path into a quote
/// that holds something already closes it and opens another.
#[test]
fn a_quote_closed_after_the_cursor_is_left_to_its_own_mark() {
    for (before, after, wanted) in [
        ("cat \"", "\"", "/tmp/my photo.png"),
        ("cat '", "'", "/tmp/my photo.png"),
        ("FILE=\"", "\" ls", "/tmp/my photo.png"),
        ("cat \"", " x\"", "/tmp/my photo.png"),
        ("echo \"$(cat \"", "\")\"", "/tmp/my photo.png"),
        ("cat \"/tmp/a", "\"", "\" \"/tmp/my photo.png"),
        ("cat '/tmp/a", "'", "' '/tmp/my photo.png"),
        ("cat \"a\\\"", "\"", "\" \"/tmp/my photo.png"),
        // Not closed after the cursor: closed here, and a space.
        ("cat \"", "", "/tmp/my photo.png\" "),
        ("cat \"", " x", "/tmp/my photo.png\" "),
        // No quote open: a mark after the cursor is not this word's.
        ("cat ", "\"x\"", "/tmp/my\\ photo.png "),
    ] {
        let text = path_as_typed(before, after, Path::new(PHOTO));
        assert_eq!(text.as_deref(), Ok(wanted), "{before:?} | {after:?}");
    }
}

/// Two paths typed one after the other into a quote the user's mark
/// closes, single or double, are read back by every shell as those
/// two paths.
#[cfg(unix)]
#[test]
fn every_shell_reads_two_paths_typed_into_a_closed_quote() {
    let nasty = "/a/it's \"so\" $HOME `id` $(id) a\\b!.png";
    let (mut lines, mut wanted) = (Vec::new(), Vec::new());
    for open in ["'", "\""] {
        let mut line = format!("cat {open}");
        for path in [PHOTO, nasty] {
            line += &path_as_typed(&line, open, Path::new(path)).unwrap();
            wanted.push(path.to_string());
        }
        let word = line.strip_prefix("cat ").unwrap();
        lines.push(format!("{word}{open}"));
    }
    every_shell_reads(&lines, &wanted);
}
