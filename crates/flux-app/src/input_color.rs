//! The colors of the command line as it is typed.
//!
//! `flux_input::highlight` says what each part of the line is; this
//! says how to paint it, which needs two things the splitter does not
//! have: the names the shell can run (told by its integration), and
//! the disk (is this word a file that is there?).
//!
//! A command the shell can run is green. One it cannot is red — but
//! only when the shell has said what it can run; with a shell that
//! tells Flux nothing, no command is called missing. A word still
//! being typed that could yet become a command is left plain. An
//! argument that names something on disk is underlined.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use flux_input::highlight::{Kind, parts};
use flux_renderer::InputPaint;
use flux_types::ResolvedTheme;

/// A line longer than this is not colored: nobody reads it as a
/// command, and the work is per keystroke.
const LINE_MOST: usize = 20_000;
/// Looking on disk for one line's words should take microseconds.
/// Longer than this and the folder is on a disk that cannot be asked
/// as keys are typed.
pub(crate) const SLOW: std::time::Duration = std::time::Duration::from_millis(25);
/// The most words looked for on disk in one line.
const PATHS_MOST: usize = 48;

/// What the painter knows of the pane the line is typed in.
pub(crate) struct Around<'a> {
    /// Every name the shell can run, if it has said.
    pub names: Option<&'a HashSet<String>>,
    /// Whether to look on disk at all (not in a folder where looking
    /// has been slow).
    pub look_on_disk: bool,
    /// The folder relative paths start from.
    pub folder: Option<&'a Path>,
    pub home: Option<PathBuf>,
}

/// A line's paint, and how long was spent looking on disk for it.
pub(crate) struct Painted {
    pub paint: Vec<InputPaint>,
    pub on_disk: std::time::Duration,
}

/// True for a word that can only be a plain command name: the one
/// kind of word Flux will call missing. Anything with other signs in
/// it (`!!`, `=ls`, `%1`, a name in another alphabet), a number, or a
/// private `_name` is something the shell may well understand.
fn plain_name(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with(['_', '-', '.', '+'])
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
        && !word.chars().all(|c| c.is_ascii_digit())
}

/// Asks the disk whether what a line names is there, and keeps
/// count: of the asking, which stops at `PATHS_MOST` a line, and of
/// the time it takes.
struct DiskLooks<'a, 'names> {
    around: &'a Around<'names>,
    looked: usize,
    took: std::time::Duration,
}

impl DiskLooks<'_, '_> {
    /// True if `text` names something on disk. False without
    /// looking where the folder is not to be looked in, or the line
    /// has had its share of looks.
    fn finds(&mut self, text: &str) -> bool {
        self.looked += 1;
        if !self.around.look_on_disk || self.looked > PATHS_MOST {
            return false;
        }
        let watch = crate::stopwatch::Stopwatch::start();
        let found = exists(text, self.around);
        self.took += watch.stop();
        found
    }
}

/// How to paint `line`, whose cursor is before character `cursor`.
pub(crate) fn paint(
    line: &str,
    cursor: usize,
    around: &Around<'_>,
    theme: &ResolvedTheme,
) -> Painted {
    if line.len() > LINE_MOST {
        return Painted {
            paint: Vec::new(),
            on_disk: std::time::Duration::ZERO,
        };
    }
    let chars: Vec<char> = line.chars().collect();
    let mut disk = DiskLooks {
        around,
        looked: 0,
        took: std::time::Duration::ZERO,
    };
    let mut out = Vec::new();
    for part in parts(line) {
        let Some(span) = chars.get(part.start..part.end) else {
            log::error!(
                "a part of the input line runs from character {} to {}, and the line has {}; it is not colored",
                part.start,
                part.end,
                chars.len()
            );
            continue;
        };
        let text: String = span.iter().collect();
        let (color, underline) = match part.kind {
            Kind::Command => {
                let typing = cursor == part.end;
                (command_color(&text, typing, &mut disk, theme), false)
            }
            // (A number before a redirect, `2>&1`, is not a file.)
            Kind::Argument => {
                let number = text.chars().all(|c| c.is_ascii_digit());
                (None, !number && disk.finds(&text))
            }
            Kind::Option => (Some(theme.ansi[6]), false),
            Kind::String => (Some(theme.ansi[3]), false),
            Kind::Variable => (Some(theme.ansi[5]), false),
            Kind::Operator => (Some(theme.ui.accent), false),
            Kind::Comment => (Some(theme.ui.input_dim), false),
            Kind::Plain => (None, false),
        };
        if color.is_some() || underline {
            out.push(InputPaint {
                start: part.start,
                end: part.end,
                color,
                underline,
            });
        }
    }
    Painted {
        paint: out,
        on_disk: disk.took,
    }
}

/// The color of a command's name: green for one that will run, red
/// for one that will not, none where Flux cannot tell. `typing`:
/// the cursor is at the end of it.
fn command_color(
    text: &str,
    typing: bool,
    disk: &mut DiskLooks<'_, '_>,
    theme: &ResolvedTheme,
) -> Option<flux_types::Color> {
    let (red, green) = (theme.ansi[1], theme.ansi[2]);
    if text.contains('/') || text.starts_with('~') {
        // A program named by its path.
        return disk.finds(text).then_some(green);
    }
    // `\ls` is `ls` with its alias passed over.
    let name = text.strip_prefix('\\').unwrap_or(text);
    let names = disk.around.names;
    match names {
        None => None,
        Some(names) if names.contains(name) => Some(green),
        // Red is a claim that this will not run, made
        // only when that is as good as certain: a
        // plain name the shell does not know, …
        Some(_) if !plain_name(name) => None,
        // … that is not the start of one it does, …
        Some(names) if typing && names.iter().any(|n| n.starts_with(name)) => None,
        // … and that is nothing on disk: zsh will
        // `cd` to a folder named alone, and open a
        // file whose ending has an alias.
        Some(_) if disk.finds(name) => None,
        Some(_) => Some(red),
    }
}

/// True if the word names something on disk: as typed, from the
/// pane's folder, with `~` as home and `\ ` as a space.
fn exists(word: &str, around: &Around<'_>) -> bool {
    let mut plain = String::with_capacity(word.len());
    let mut chars = word.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => plain.extend(chars.next()),
            c => plain.push(c),
        }
    }
    if plain.is_empty() {
        return false;
    }
    let path = if plain == "~" {
        match &around.home {
            Some(home) => home.clone(),
            None => return false,
        }
    } else if let Some(rest) = plain.strip_prefix("~/") {
        match &around.home {
            Some(home) => home.join(rest),
            None => return false,
        }
    } else if Path::new(&plain).is_absolute() {
        PathBuf::from(&plain)
    } else {
        match around.folder {
            Some(folder) => folder.join(&plain),
            None => return false,
        }
    };
    // `symlink_metadata`: a link is there even if what it points to
    // is not, and nothing is followed onto another disk to find out.
    path.symlink_metadata().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> HashSet<String> {
        list.iter().map(ToString::to_string).collect()
    }

    /// (text, color, underline) for each painted part.
    fn painted(
        line: &str,
        cursor: usize,
        around: &Around<'_>,
    ) -> Vec<(String, Option<usize>, bool)> {
        let theme = ResolvedTheme::default();
        let chars: Vec<char> = line.chars().collect();
        paint(line, cursor, around, &theme)
            .paint
            .into_iter()
            .map(|paint| {
                (
                    chars[paint.start..paint.end].iter().collect(),
                    paint
                        .color
                        .and_then(|color| theme.ansi.iter().position(|ansi| *ansi == color)),
                    paint.underline,
                )
            })
            .collect()
    }

    #[test]
    fn a_command_is_green_if_the_shell_can_run_it_and_red_if_not() {
        let known = names(&["git", "grep", "gs"]);
        let around = Around {
            names: Some(&known),
            look_on_disk: true,
            folder: None,
            home: None,
        };
        let line = "git status | gerp x";
        assert_eq!(
            painted(line, 0, &around)
                .into_iter()
                .filter(|(text, ..)| text == "git" || text == "gerp")
                .collect::<Vec<_>>(),
            [
                ("git".to_string(), Some(2), false),
                ("gerp".to_string(), Some(1), false)
            ]
        );
        // Still typing a word that could become a command: plain.
        assert!(painted("gi", 2, &around).is_empty());
        // The cursor has moved on: it is what it is.
        assert_eq!(painted("gi x", 4, &around)[0].1, Some(1));
        // Nothing starts with it: red at once.
        assert_eq!(painted("zz", 2, &around)[0].1, Some(1));
    }

    #[test]
    fn a_shell_that_says_nothing_has_no_missing_commands() {
        let around = Around {
            names: None,
            look_on_disk: true,
            folder: None,
            home: None,
        };
        let got = painted("nosuch -x 'a' $HOME", 0, &around);
        assert_eq!(
            got,
            [
                ("-x".to_string(), Some(6), false),
                ("'a'".to_string(), Some(3), false),
                ("$HOME".to_string(), Some(5), false),
            ]
        );
    }

    #[test]
    fn a_word_that_names_something_on_disk_is_underlined() {
        let folder = std::env::temp_dir().join(format!("flux-paint-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("a b.txt"), "x").unwrap();
        std::fs::write(folder.join("run.sh"), "x").unwrap();
        let known = names(&["cat"]);
        let around = Around {
            names: Some(&known),
            look_on_disk: true,
            folder: Some(&folder),
            home: Some(folder.clone()),
        };
        let got = painted(r"cat src nope a\ b.txt ~/src ~", 0, &around);
        let underlined: Vec<&str> = got
            .iter()
            .filter(|(_, _, underline)| *underline)
            .map(|(text, ..)| text.as_str())
            .collect();
        assert_eq!(underlined, ["src", r"a\ b.txt", "~/src", "~"]);
        // A program named by its path: green if it is there, plain
        // (never red) if not.
        assert_eq!(painted("./run.sh", 0, &around)[0].1, Some(2));
        assert!(painted("./nope.sh", 0, &around).is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Red says "this will not run". Everyday zsh that does run —
    /// though it is no name the shell listed — must never be red.
    #[test]
    fn what_the_shell_may_well_run_is_never_red() {
        let folder = std::env::temp_dir().join(format!("flux-red-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("notes.txt"), "x").unwrap();
        let known = names(&["ls", "cat", "echo", "cd", "make", "if", "then", "fi", "[["]);
        let around = Around {
            names: Some(&known),
            look_on_disk: true,
            folder: Some(&folder),
            home: None,
        };
        for line in [
            // A folder named alone (AUTO_CD), and a file whose ending
            // has an alias.
            "src",
            "..",
            "notes.txt",
            // An alias passed over; history; `=cmd`; a job; a number.
            "\\ls",
            "ls | \\cat",
            "!!",
            "=ls",
            "%1",
            "1",
            // Arrays, arithmetic, assignments, a function made.
            "a=(1 2 3)",
            "echo $((1+2))",
            "((x++))",
            "x+=1",
            "arr[1]=x",
            "foo() { ls }",
            // A here-document's text.
            "cat <<EOF\nhello world\nEOF",
            // Names in other alphabets, and private ones.
            "café",
            "_helper",
            "if [[ -f x ]]; then ls; fi",
            "(cd src && make)",
        ] {
            let red: Vec<_> = painted(line, 0, &around)
                .into_iter()
                .filter(|(_, color, _)| *color == Some(1))
                .collect();
            assert!(red.is_empty(), "{line:?} has red: {red:?}");
        }
        // And a plain name that is none of these still is.
        assert_eq!(painted("gerp x", 0, &around)[0].1, Some(1));
        // Told not to look on disk, it does not: nothing underlined.
        let blind = Around {
            names: Some(&known),
            look_on_disk: false,
            folder: Some(&folder),
            home: None,
        };
        assert!(painted("cat src", 0, &blind).iter().all(|(.., line)| !line));
        // A lone backslash, and the 2 of `2>&1`, name no file.
        std::fs::write(folder.join("2"), "x").unwrap();
        assert!(
            painted("ls \\ 2>&1", 0, &around)
                .iter()
                .all(|(.., line)| !line)
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_huge_line_is_left_alone() {
        let around = Around {
            names: None,
            look_on_disk: true,
            folder: None,
            home: None,
        };
        let line = format!("echo {}", "'x' ".repeat(10_000));
        assert!(
            paint(&line, 0, &around, &ResolvedTheme::default())
                .paint
                .is_empty()
        );
    }
}
