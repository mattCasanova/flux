use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use flux_paneframe::HiddenBytes;

use crate::constants::{CUT_MARK, LINE_BREAKS, MOST_CHARACTERS, NO_TEXT};

// What a row or a header says of a folder, a branch or a command, made a
// line that may be measured and drawn. Each may hold any byte and be 64 KiB
// long, and is measured several times a draw on the thread that draws. So
// all of them come through here, and what is past the most characters a
// line may have is cut off before anything is measured.

// Its start, with the mark after it where that is not all.
pub(crate) fn in_a_line(text: &str) -> String {
    let mut characters = text.chars().map(shown);
    let mut line: String = characters.by_ref().take(MOST_CHARACTERS).collect();
    if characters.next().is_some() {
        line.push(CUT_MARK);
    }
    line
}

// Its end, with the mark before it, as a path's last names say the most.
pub(crate) fn path_in_a_line(path: &str) -> String {
    let past = path.chars().count().saturating_sub(MOST_CHARACTERS);
    let mark = (past > 0).then_some(CUT_MARK);
    let end = path.chars().skip(past).map(shown);
    mark.into_iter().chain(end).collect()
}

pub(crate) fn as_a_line(bytes: &HiddenBytes) -> String {
    in_a_line(&String::from_utf8_lossy(bytes.as_bytes()))
}

// The first line of a command that has anything on it.
pub(crate) fn first_line(command: &HiddenBytes) -> Option<String> {
    let text = String::from_utf8_lossy(command.as_bytes());
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).map(in_a_line)
}

// A program's own line of what it is doing, in quotes: these are its
// words, and not Flux's.
pub(crate) fn quoted_line(words: &HiddenBytes) -> Option<String> {
    let line = first_line(words)?;
    Some(format!("\u{201c}{line}\u{201d}"))
}

// A program's title. None where nothing of it would be seen: a row of
// marks says less than its folder.
pub(crate) fn title_line(title: &HiddenBytes) -> Option<String> {
    let text = String::from_utf8_lossy(title.as_bytes());
    let is_seen = |character: char| !character.is_whitespace() && shown(character) != NO_TEXT;
    text.chars().any(is_seen).then(|| in_a_line(text.trim()))
}

// A tab is a space, as it is to whoever reads it. What would break the
// line, draw nothing or reorder what is beside it shows as a mark: a name
// is not to be read as another.
fn shown(character: char) -> char {
    match character {
        '\t' => ' ',
        _ if character.is_control() => NO_TEXT,
        _ if LINE_BREAKS.contains(&character) || is_unseen(character) => NO_TEXT,
        _ => character,
    }
}

// The old Flux's, and the Arabic letter mark, which reorders too.
const fn is_unseen(character: char) -> bool {
    matches!(
        character,
        '\u{ad}'
            | '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    )
}

// A folder as a header and the strip at the window's foot say it: under
// the home folder, from `~`.
pub(crate) fn folder_said(folder: &HiddenBytes, home: Option<&Path>) -> String {
    path_said(Path::new(OsStr::from_bytes(folder.as_bytes())), home)
}

// The same of a file.
pub(crate) fn path_said(path: &Path, home: Option<&Path>) -> String {
    let under_home = home.and_then(|home| path.strip_prefix(home).ok());
    let text = match under_home {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.to_string_lossy()),
        None => path.to_string_lossy().into_owned(),
    };
    path_in_a_line(&text)
}

#[cfg(test)]
mod tests {
    use super::{as_a_line, first_line, in_a_line, path_in_a_line, title_line};

    #[test]
    fn a_command_of_several_lines_is_its_first_with_anything_on_it() {
        let of = |typed: &[u8]| first_line(&typed.to_vec().into());
        assert_eq!(of(b"make").as_deref(), Some("make"));
        assert_eq!(of(b"for x in a b\ndo\n").as_deref(), Some("for x in a b"));
        assert_eq!(of(b"\n  \n  ls\t-l \r\nx").as_deref(), Some("ls -l"));
        assert_eq!(of(b" \n"), None);
        assert_eq!(of(b""), None);
    }

    #[test]
    fn what_is_no_text_or_would_break_the_line_is_a_mark() {
        let odd = b"b\xff\x1b[31m".to_vec().into();
        assert_eq!(as_a_line(&odd), "b\u{fffd}\u{fffd}[31m");
        assert_eq!(first_line(&odd).as_deref(), Some("b\u{fffd}\u{fffd}[31m"));
        assert_eq!(
            in_a_line("a\u{2028}b\u{2029}c\nd"),
            "a\u{fffd}b\u{fffd}c\u{fffd}d"
        );
    }

    #[test]
    fn what_reorders_text_or_cannot_be_seen_is_a_mark_and_what_can_is_as_it_was() {
        for unseen in [
            '\u{ad}', '\u{61c}', '\u{200b}', '\u{200d}', '\u{200e}', '\u{200f}', '\u{202a}',
            '\u{202e}', '\u{2060}', '\u{2066}', '\u{2069}', '\u{206f}', '\u{feff}',
        ] {
            let name = format!("a{unseen}b");
            assert_eq!(in_a_line(&name), "a\u{fffd}b", "{:x}", u32::from(unseen));
            assert_eq!(path_in_a_line(&name), "a\u{fffd}b");
            let typed = name.into_bytes().into();
            assert_eq!(first_line(&typed).as_deref(), Some("a\u{fffd}b"));
        }
        for seen in [
            "caf\u{e9}",
            "日本語",
            "\u{5e9}\u{5dc}",
            "a\u{2010}b",
            "\u{1f600}",
        ] {
            assert_eq!(in_a_line(seen), seen);
            assert_eq!(path_in_a_line(seen), seen);
        }
    }

    #[test]
    fn a_title_of_nothing_that_can_be_seen_is_none_and_of_one_that_can_is_whole() {
        let of = |title: &str| title_line(&title.as_bytes().to_vec().into());
        let long = "\u{200b}".repeat(600);
        for unseen in ["", " \t", "\u{200b}", "\u{202e} \u{feff}\x7f", &long] {
            assert_eq!(of(unseen), None, "{}", unseen.escape_unicode());
        }
        assert_eq!(of("\u{200b}a").as_deref(), Some("\u{fffd}a"));
        assert_eq!(of(" notes.md ").as_deref(), Some("notes.md"));
    }

    #[test]
    fn a_text_of_any_length_has_a_most_before_it_is_measured() {
        let most = "é".repeat(500);
        assert_eq!(in_a_line(&most), most);
        assert_eq!(path_in_a_line(&most), most);
        let long = format!("start{}end", "é".repeat(65_536));
        for (line, starts, ends) in [
            (in_a_line(&long), "starté", "é\u{2026}"),
            (path_in_a_line(&long), "\u{2026}é", "éend"),
            (
                as_a_line(&long.clone().into_bytes().into()),
                "starté",
                "é\u{2026}",
            ),
        ] {
            assert_eq!(line.chars().count(), 501);
            assert!(line.starts_with(starts) && line.ends_with(ends), "{line}");
        }
        let typed = long.into_bytes().into();
        let first = first_line(&typed).expect("a line");
        assert_eq!(first.chars().count(), 501);
    }
}
