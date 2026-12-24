use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use flux_words::{AtCaret, Part, Piece, Quote, Quotes, literal, written};

use crate::constants::{IN_THIS_FOLDER, SLASH, STARTS_AN_OPTION};
use crate::fold::fold;

// A change to the line. The caret goes to the end of the text put in.
#[derive(Clone, PartialEq, Eq)]
pub struct Edit {
    // In bytes of the line as it was asked about.
    pub over: Range<usize>,
    pub text: String,
}

impl Debug for Edit {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Edit")
            .field("over", &self.over)
            .finish_non_exhaustive()
    }
}

// Where in the line a name goes: after what is kept of the word as it was
// typed, and up to what is left of the name past the caret.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) starts: Spot,
    // It starts its word, so it could be read as an option.
    is_a_whole_path: bool,
    caret: Spot,
    past: Past,
}

// A byte of the line, and the quote open there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Spot {
    pub(crate) at: usize,
    pub(crate) quote: Quote,
}

// What is typed of the same name past the caret.
#[derive(Clone, PartialEq, Eq)]
struct Past {
    // Folded. None where only the shell can say it.
    says: Option<String>,
    ends: Spot,
    // Just past the slash that ends it, where one does.
    slash: Option<Spot>,
    // Just past the mark that closes the quote it ends in.
    closed: Option<usize>,
}

impl Place {
    // Of a name that starts there. A path's ends at a slash.
    pub(crate) fn of(
        line: &str,
        caret: usize,
        word: &AtCaret,
        starts: Spot,
        is_path: bool,
    ) -> Self {
        let caret = Spot {
            at: caret,
            quote: word.word.open,
        };
        let is_a_slash = |piece: &Piece| is_path && piece.part == Part::Char(SLASH);
        let mut parts = word.rest.splitn(2, is_a_slash);
        let name = parts.next().unwrap_or_default();
        let ends = name.last().map_or(caret, Spot::after);
        let mark = ends.quote.closes();
        let after = line.get(ends.at..).unwrap_or_default();
        Self {
            starts,
            is_a_whole_path: is_path && starts.at == word.starts,
            caret,
            past: Past {
                says: literal(name).map(|name| fold(&name)),
                ends,
                slash: word.rest.get(name.len()).map(Spot::after),
                closed: (!mark.is_empty() && after.starts_with(mark)).then(|| ends.at + mark.len()),
            },
        }
    }

    // All of a name that starts as was `typed`. What is typed of it past the
    // caret already is not written twice, nor is a quote's mark, nor a slash.
    pub(crate) fn takes(&self, name: &str, typed: &str, is_a_folder: bool) -> Edit {
        let past = &self.past;
        let folded = fold(name);
        let left = folded.strip_prefix(typed).unwrap_or_default();
        let is_said = past.says.as_ref().is_some_and(|says| left.ends_with(says));
        let ends = if is_said { past.ends } else { self.caret };
        let closed = |at| Spot {
            at,
            quote: Quote::None,
        };
        // A folder leaves its quote open, for the rest of the path.
        let to = match past.slash {
            Some(slash) if is_a_folder && is_said => slash,
            _ if is_a_folder => ends,
            None if is_said => closed(past.closed.unwrap_or(ends.at)),
            Some(_) | None => ends,
        };
        let slash = if is_a_folder { "/" } else { "" };
        self.edit(&format!("{name}{slash}"), to)
    }

    // The start several names share. None with more of a name past the caret,
    // which it may hold too.
    pub(crate) fn begins(&self, names: &str) -> Option<Edit> {
        let is_at_the_end = self.past.says.as_ref().is_some_and(String::is_empty);
        is_at_the_end.then(|| self.edit(names, self.caret))
    }

    // The slash of a folder whose name is typed in full.
    pub(crate) fn slash(&self) -> Edit {
        let is_at_the_end = self.past.says.as_ref().is_some_and(String::is_empty);
        let slash = self.past.slash.filter(|_| is_at_the_end);
        let to = slash.unwrap_or(self.caret);
        Edit {
            over: self.caret.at..to.at,
            text: written(
                "/",
                Quotes {
                    before: self.caret.quote,
                    within: self.caret.quote,
                    after: to.quote,
                },
            ),
        }
    }

    // In the quote the name starts in, or else the one opened as it was typed.
    fn edit(&self, name: &str, to: Spot) -> Edit {
        let within = match self.starts.quote {
            Quote::None => self.caret.quote,
            open => open,
        };
        let is_like_an_option = self.is_a_whole_path && name.starts_with(STARTS_AN_OPTION);
        let guard = if is_like_an_option {
            IN_THIS_FOLDER
        } else {
            ""
        };
        Edit {
            over: self.starts.at..to.at,
            text: written(
                &format!("{guard}{name}"),
                Quotes {
                    before: self.starts.quote,
                    within,
                    after: to.quote,
                },
            ),
        }
    }
}

impl Spot {
    pub(crate) const fn after(piece: &Piece) -> Self {
        Self {
            at: piece.at.end,
            quote: piece.quote,
        }
    }
}
