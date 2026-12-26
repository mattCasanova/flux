use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

use flux_complete::Around;
use flux_views::{Ink, Painted};
use flux_words::{Part, Piece, Quote, Role, Token, TokenKind, Word, literal, tokens};

use crate::constants::{MOST_COLORED_BYTES, MOST_PATHS_LOOKED_AT};

// Every name a pane's shell can run, as it has said.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Names(HashSet<String>);

impl Names {
    // One that is no text is typed by nobody.
    pub(crate) fn of(said: &[u8]) -> Self {
        let names = said.split(|byte| *byte == b' ');
        let names = names.filter_map(|name| str::from_utf8(name).ok());
        Self(names.map(str::to_owned).collect())
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

// What the colors of a line turn on besides the line.
#[derive(Clone, Copy)]
pub(crate) struct Known<'a> {
    // None where the shell has said none: then no command is missing.
    pub(crate) names: Option<&'a Names>,
    pub(crate) around: &'a Around,
    // Whether there is anything there, of those the disk was asked for.
    pub(crate) there: &'a HashMap<PathBuf, bool>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Coloring {
    // First to last.
    pub(crate) painted: Vec<Painted>,
    // What the disk is to be asked for: it is not known yet.
    pub(crate) unknown: Vec<PathBuf>,
}

// The colors of a line as it is typed: the old Flux's rules. Red is said of
// nothing that may well run.
pub(crate) fn coloring(line: &str, caret: usize, known: Known<'_>) -> Coloring {
    let mut reads = Reads {
        caret,
        known,
        looked_at: 0,
        coloring: Coloring::default(),
        inner: Vec::new(),
    };
    if line.len() > MOST_COLORED_BYTES {
        return reads.coloring;
    }
    reads.inner.push(0..line.len());
    while let Some(at) = reads.inner.pop() {
        if let Some(text) = line.get(at.clone()) {
            reads.line(text, at.start);
        }
    }
    let mut coloring = reads.coloring;
    coloring.painted.sort_by_key(|painted| painted.at.start);
    coloring
}

struct Reads<'a> {
    caret: usize,
    known: Known<'a>,
    looked_at: usize,
    coloring: Coloring,
    // Of the lines inside the line, which are read in their turn.
    inner: Vec<Range<usize>>,
}

impl Reads<'_> {
    // One whose first byte is so far into the whole.
    fn line(&mut self, text: &str, start: usize) {
        let all = tokens(text);
        for (nth, token) in all.iter().enumerate() {
            let at = start + token.at.start..start + token.at.end;
            let ink = match &token.kind {
                TokenKind::Word(word) => {
                    let is_made = is_a_function(all.get(nth..).unwrap_or_default());
                    self.word(word, at, (text, start), is_made);
                    continue;
                }
                TokenKind::Joins | TokenKind::Opens | TokenKind::Closes | TokenKind::Redirects => {
                    Ink::Sign
                }
                TokenKind::Comment => Ink::Comment,
                TokenKind::LineEnd | TokenKind::HereText => continue,
            };
            self.paint(at, ink, false);
        }
    }

    fn paint(&mut self, at: Range<usize>, ink: Ink, is_there: bool) {
        if ink != Ink::Plain || is_there {
            self.coloring.painted.push(Painted { at, ink, is_there });
        }
    }

    // Only a word with no quotes and nothing for the shell to say is a
    // command's name, an option or a path: of any other each piece is what it
    // is.
    fn word(&mut self, word: &Word, at: Range<usize>, line: (&str, usize), is_made: bool) {
        let is_bare =
            |piece: &Piece| piece.quote == Quote::None && matches!(piece.part, Part::Char(_));
        let bare = literal(&word.pieces).filter(|_| word.pieces.iter().all(is_bare));
        let Some(text) = bare else {
            return self.pieces(word, at, line);
        };
        let from_home = word.pieces.first().is_some_and(|first| first.is_bare('~'));
        match word.role {
            Role::Command | Role::Keyword | Role::Runner => {
                if !is_made {
                    let ink = self.command(&text, self.caret == at.end, from_home);
                    self.paint(at, ink, false);
                }
            }
            Role::OfARunner | Role::Argument if text.starts_with('-') => {
                self.paint(at, Ink::Option, false);
            }
            Role::OfARunner | Role::Argument | Role::Target => {
                let is_a_number = text.bytes().all(|byte| byte.is_ascii_digit());
                let is_there = !is_a_number && self.is_there(&text, from_home) == Some(true);
                self.paint(at, Ink::Plain, is_there);
            }
            Role::Assignment | Role::EndsHereText | Role::Value => {}
        }
    }

    // What lies between two pieces is a quote's own mark.
    fn pieces(&mut self, word: &Word, at: Range<usize>, (text, start): (&str, usize)) {
        let mut end = at.start;
        for piece in &word.pieces {
            let its = start + piece.at.start..start + piece.at.end;
            self.quote_marks(end..its.start, (text, start));
            end = its.end;
            match &piece.part {
                Part::Command(inner) => {
                    let inside = start + inner.start..start + inner.end;
                    self.paint(its.start..inside.start, Ink::Sign, false);
                    self.paint(inside.end..its.end, Ink::Sign, false);
                    self.inner.push(inside);
                }
                Part::Expansion => self.paint(its, Ink::Variable, false),
                Part::Char(_) if piece.quote != Quote::None => self.quoted(its),
                Part::Char(_) => {}
            }
        }
        self.quote_marks(end..at.end, (text, start));
    }

    fn quote_marks(&mut self, at: Range<usize>, (text, start): (&str, usize)) {
        let marks = text.get(at.start - start..at.end - start);
        if marks.is_some_and(|marks| marks.contains(['\'', '"'])) {
            self.quoted(at);
        }
    }

    // Side by side they are one part.
    fn quoted(&mut self, at: Range<usize>) {
        match self.coloring.painted.last_mut() {
            Some(last) if last.ink == Ink::Quoted && last.at.end == at.start => {
                last.at.end = at.end;
            }
            _ => self.paint(at, Ink::Quoted, false),
        }
    }

    fn command(&mut self, name: &str, is_typed: bool, from_home: bool) -> Ink {
        if name.contains('/') || from_home {
            return match self.is_there(name, from_home) {
                Some(true) => Ink::Runs,
                Some(false) | None => Ink::Plain,
            };
        }
        let Some(Names(names)) = self.known.names else {
            return Ink::Plain;
        };
        // One still being typed runs as long as a name begins with it, as it
        // may yet be that one (Matt, 2026-12-25).
        let begins_one = || is_typed && names.iter().any(|known| known.starts_with(name));
        if names.contains(name) || begins_one() {
            return Ink::Runs;
        }
        // A folder is not missing: zsh goes to it by its name alone.
        let may_run = !is_a_plain_name(name) || self.is_there(name, from_home) != Some(false);
        if may_run { Ink::Plain } else { Ink::Missing }
    }

    // None where that is not known: the disk is to be asked, or has been for as
    // much of one line as it is asked for.
    fn is_there(&mut self, name: &str, from_home: bool) -> Option<bool> {
        let Some(path) = path_of(name, from_home, self.known.around) else {
            return Some(false);
        };
        if let Some(is_there) = self.known.there.get(&path) {
            return Some(*is_there);
        }
        self.looked_at += 1;
        if self.looked_at <= MOST_PATHS_LOOKED_AT {
            self.coloring.unknown.push(path);
        }
        None
    }
}

// `name()`: a function is being made, and no command run.
fn is_a_function(from: &[Token]) -> bool {
    let [name, opens, closes, ..] = from else {
        return false;
    };
    opens.kind == TokenKind::Opens
        && closes.kind == TokenKind::Closes
        && (name.at.end, opens.at.end) == (opens.at.start, closes.at.start)
}

// The one kind of word that is ever said to be missing. Any other (`!!`, `=ls`,
// `%1`, a number, `_mine`) is something a shell may well know.
fn is_a_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['_', '-', '.', '+'])
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._+-".contains(&byte))
        && !name.bytes().all(|byte| byte.is_ascii_digit())
}

// None where it is not known what it would be named from.
fn path_of(name: &str, from_home: bool, around: &Around) -> Option<PathBuf> {
    let after_home = name.strip_prefix('~').filter(|_| from_home);
    if let Some(rest) = after_home {
        let home = around.home.as_ref()?;
        return match rest.strip_prefix('/') {
            Some("") => Some(home.clone()),
            Some(rest) => Some(home.join(rest)),
            None => rest.is_empty().then(|| home.clone()),
        };
    }
    if name.is_empty() {
        return None;
    }
    if name.starts_with('/') {
        return Some(PathBuf::from(name));
    }
    around.panes.as_ref().map(|folder| folder.join(name))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use flux_complete::Around;
    use flux_views::Ink;

    use super::{Coloring, Known, Names, coloring};

    const NAMES: &[u8] = b"git grep gs ls cat echo cd make if then fi [[ sudo";
    const THERE: [&str; 4] = ["/w/src", "/w/a b.txt", "/home/me/src", "/w/run.sh"];

    fn colored(line: &str, caret: usize) -> Coloring {
        let names = Names::of(NAMES);
        let around = Around {
            home: Some(PathBuf::from("/home/me")),
            panes: Some(PathBuf::from("/w")),
            hidden_too: false,
        };
        let mut there: HashMap<PathBuf, bool> =
            THERE.map(|path| (PathBuf::from(path), true)).into();
        // As the disk answers, whatever is asked for next.
        loop {
            let known = Known {
                names: Some(&names),
                around: &around,
                there: &there,
            };
            let coloring = coloring(line, caret, known);
            if coloring.unknown.is_empty() {
                return coloring;
            }
            there.extend(coloring.unknown.into_iter().map(|path| (path, false)));
        }
    }

    fn inks(line: &str, caret: usize) -> Vec<(String, Ink, bool)> {
        let painted = colored(line, caret).painted.into_iter();
        painted
            .map(|part| {
                let text = line.get(part.at).expect("whole characters");
                (text.to_owned(), part.ink, part.is_there)
            })
            .collect()
    }

    fn part(text: &str, ink: Ink) -> (String, Ink, bool) {
        (text.to_owned(), ink, false)
    }

    #[test]
    fn each_part_of_a_line_is_what_it_is_and_what_is_inside_it_too() {
        assert_eq!(
            inks("sudo git -x 'a b'\"$X\" | gerp $(ls -l) >out # end", 0),
            [
                part("sudo", Ink::Runs),
                part("git", Ink::Runs),
                part("-x", Ink::Option),
                part("'a b'\"", Ink::Quoted),
                part("$X", Ink::Variable),
                part("\"", Ink::Quoted),
                part("|", Ink::Sign),
                part("gerp", Ink::Missing),
                part("$(", Ink::Sign),
                part("ls", Ink::Runs),
                part("-l", Ink::Option),
                part(")", Ink::Sign),
                part(">", Ink::Sign),
                part("# end", Ink::Comment),
            ]
        );
    }

    #[test]
    fn a_command_runs_while_a_name_begins_with_it_and_is_missing_once_none_does() {
        assert_eq!(inks("gi", 2), [part("gi", Ink::Runs)], "it may be git yet");
        assert_eq!(inks("gi x", 4), [part("gi", Ink::Missing)]);
        assert_eq!(inks("zz", 2), [part("zz", Ink::Missing)]);
        let around = Around::default();
        let known = Known {
            names: None,
            around: &around,
            there: &HashMap::new(),
        };
        assert_eq!(
            coloring("zz", 0, known),
            Coloring::default(),
            "none is known"
        );
    }

    #[test]
    fn what_is_on_the_disk_is_marked_and_what_is_not_known_is_asked_for() {
        let there = |line| -> Vec<String> {
            let parts = inks(line, 0).into_iter();
            parts.filter(|part| part.2).map(|part| part.0).collect()
        };
        assert_eq!(
            there(r"cat src nope a\ b.txt ~/src '~/src' >src"),
            ["src", r"a\ b.txt", "~/src", "src"]
        );
        assert_eq!(inks("./run.sh", 0), [part("./run.sh", Ink::Runs)]);
        assert_eq!(inks("./gone.sh", 0), [], "never said to be missing");
        assert_eq!(inks("/w/run.sh", 0), [part("/w/run.sh", Ink::Runs)]);
        let around = Around::default();
        let known = Known {
            names: None,
            around: &around,
            there: &HashMap::new(),
        };
        let asks = coloring("cat /x y 12 -z", 0, known).unknown;
        assert_eq!(asks, [PathBuf::from("/x")], "with no folder known");
    }

    // The old Flux's list of what does run.
    #[test]
    fn what_a_shell_may_well_run_is_never_missing() {
        for line in [
            "src",
            "..",
            r"\ls",
            r"ls | \cat",
            "!!",
            "=ls",
            "%1",
            "1",
            "a=(1 2 3)",
            "echo $((1+2))",
            "((x++))",
            "x+=1",
            "arr[1]=x",
            "foo() { ls }",
            "cat <<EOF\nhello world\nEOF",
            "caf\u{e9}",
            "_helper",
            "if [[ -f x ]]; then ls; fi",
            "(cd src && make)",
        ] {
            let inks = inks(line, 0);
            assert!(inks.iter().all(|part| part.1 != Ink::Missing), "{inks:?}");
        }
    }

    #[test]
    fn a_line_too_long_to_read_as_a_command_has_no_colors() {
        let line = format!("echo {}", "'x' ".repeat(10_000));
        assert_eq!(colored(&line, 0), Coloring::default());
    }
}
