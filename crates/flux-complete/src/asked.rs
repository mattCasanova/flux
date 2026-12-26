use std::fmt::{self, Debug, Formatter};

use flux_words::{AtCaret, Part, Piece, Quote, Role, Token, TokenKind, Word, at_caret, literal};

use crate::candidate::{Candidate, Kind, Row};
use crate::constants::{FOLDER_ABOVE, HIDES, SLASH, TAKE_BRANCHES, TAKE_FOLDERS};
use crate::edit::{Edit, Place, Spot};
use crate::fold::{fold, folded_from};
use crate::look::{Around, Found, Look, Unoffered, folder, is_from_home};

// The word at the caret, as something to complete. It is worked out from the
// line alone: asked again after each key, it says whether what was looked up
// for the last one still serves (`look`).
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    look: Look,
    // Links to folders with them.
    folders_only: bool,
    // What the names offered begin with, folded.
    typed: String,
    // Names of files that start with a dot are offered with no dot typed.
    hidden_too: bool,
    place: Place,
}

impl Debug for Asked {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Asked")
            .field("look", &self.look)
            .finish_non_exhaustive()
    }
}

// What fits it, of what was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fits<'found> {
    pub those: Vec<&'found Candidate>,
    // There may be others.
    pub is_cut: bool,
}

pub fn asked(line: &str, caret: usize, around: &Around) -> Result<Asked, Unoffered> {
    let word = at_caret(line, caret).ok_or(Unoffered::NotSure)?;
    match takes(&word)? {
        Takes::Paths => path((line, caret), &word, around, false),
        Takes::Folders => path((line, caret), &word, around, true),
        Takes::Branches => {
            let look = Look::Branches(around.panes()?.to_path_buf());
            name((line, caret), &word, look)
        }
        Takes::Names => commands_name((line, caret), &word),
    }
}

// With none of it typed every name there is would fit. With more of the word
// past the caret a name put before that may make another thing of it: `f|=x`
// would be a variable set.
fn commands_name(at: (&str, usize), word: &AtCaret) -> Result<Asked, Unoffered> {
    if !word.rest.is_empty() {
        return Err(Unoffered::NotSure);
    }
    let asked = name(at, word, Look::Names)?;
    if asked.typed.is_empty() {
        return Err(Unoffered::CommandsName);
    }
    Ok(asked)
}

// A whole word that is a name and no path.
fn name((line, caret): (&str, usize), word: &AtCaret, look: Look) -> Result<Asked, Unoffered> {
    let typed = literal(&word.word.pieces).ok_or(Unoffered::HoldsAnExpansion)?;
    let starts = Spot {
        at: word.starts,
        quote: Quote::None,
    };
    Ok(Asked {
        look,
        folders_only: false,
        typed: fold(&typed),
        // No name here is a file's.
        hidden_too: true,
        place: Place::of(line, caret, word, starts, false),
    })
}

enum Takes {
    Paths,
    Folders,
    Branches,
    Names,
}

fn takes(word: &AtCaret) -> Result<Takes, Unoffered> {
    match word.word.role {
        Role::Argument => Ok(for_an_argument(&word.before)),
        Role::Target | Role::Value => Ok(Takes::Paths),
        // A command named by its path.
        Role::Command if word.word.pieces.iter().any(is_a_slash) => Ok(Takes::Paths),
        // As it is typed a keyword or a runner may yet be a longer name: `if`
        // begins `ifconfig`.
        Role::Command | Role::Keyword | Role::Runner => Ok(Takes::Names),
        Role::Assignment | Role::OfARunner | Role::EndsHereText => Err(Unoffered::NoPathGoesThere),
    }
}

fn for_an_argument(before: &[Token]) -> Takes {
    let words = || {
        before.iter().rev().filter_map(|token| match &token.kind {
            TokenKind::Word(word) => Some(word),
            _ => None,
        })
    };
    let command = words()
        .find(|word| word.role == Role::Command)
        .and_then(says);
    let Some(command) = command else {
        return Takes::Paths;
    };
    if TAKE_FOLDERS.contains(&command.as_str()) {
        return Takes::Folders;
    }
    let mut arguments = words()
        .take_while(|word| word.role != Role::Command)
        .filter(|word| word.role == Role::Argument);
    let first = arguments.next().and_then(says);
    let is_the_only_one = arguments.next().is_none();
    let is_a_branchs = first.is_some_and(|first| {
        let both = (command.as_str(), first.as_str());
        is_the_only_one && TAKE_BRANCHES.contains(&both)
    });
    if is_a_branchs {
        Takes::Branches
    } else {
        Takes::Paths
    }
}

fn says(word: &Word) -> Option<String> {
    literal(&word.pieces)
}

fn is_a_slash(piece: &Piece) -> bool {
    piece.part == Part::Char(SLASH)
}

// Cut after its last slash: before it the folder, kept as it was typed, and
// after it the start of a name.
fn path(
    (line, caret): (&str, usize),
    word: &AtCaret,
    around: &Around,
    folders_only: bool,
) -> Result<Asked, Unoffered> {
    let pieces = &word.word.pieces;
    let cut = pieces.iter().rposition(is_a_slash).map_or(0, |at| at + 1);
    let (of_folder, of_name) = pieces.split_at_checked(cut).unwrap_or((&[], pieces));
    let typed = literal(of_name).ok_or(Unoffered::HoldsAnExpansion)?;
    let is_home = is_from_home(pieces)? && of_folder.is_empty();
    let starts = of_folder.last().map_or(
        Spot {
            at: word.starts,
            quote: Quote::None,
        },
        Spot::after,
    );
    Ok(Asked {
        look: if is_home || typed == FOLDER_ABOVE {
            Look::Nowhere
        } else {
            Look::Folder(folder(of_folder, around)?)
        },
        folders_only,
        typed: fold(&typed),
        hidden_too: around.hidden_too,
        place: Place::of(line, caret, word, starts, true),
    })
}

impl Asked {
    #[must_use]
    pub const fn look(&self) -> &Look {
        &self.look
    }

    // The byte of the line its names start at: after the last slash that is
    // typed, or else where the word does.
    #[must_use]
    pub const fn starts(&self) -> usize {
        self.place.starts.at
    }

    // Those of what was found that fit what is typed, in its order. A file's
    // name that starts with a dot is there once a dot is typed; before that
    // it is after the others, or not there at all (the old Flux's
    // `show_hidden`). None where that was found for another question.
    #[must_use]
    pub fn fits<'found>(&self, found: &'found Found) -> Option<Fits<'found>> {
        if *found.look() != self.look {
            return None;
        }
        let is_a_path = matches!(self.look, Look::Folder(_));
        let dot_is_typed = self.typed.starts_with(HIDES);
        let is_hidden =
            |one: &&Candidate| is_a_path && !dot_is_typed && one.name().starts_with(HIDES);
        let fitting = found
            .candidates()
            .iter()
            .filter(|one| !self.folders_only || one.kind().is_a_folder())
            .filter(|one| one.folded().starts_with(&self.typed));
        let (hidden, mut those): (Vec<_>, Vec<_>) = fitting.partition(is_hidden);
        if self.hidden_too {
            those.extend(hidden);
        }
        Some(Fits {
            those,
            is_cut: found.is_cut(),
        })
    }

    #[must_use]
    pub fn row(&self, of: &Candidate) -> Row {
        let slash = if self.gives_a_slash(of.kind()) {
            "/"
        } else {
            ""
        };
        Row {
            name: format!("{}{slash}", of.name()),
            typed: folded_from(of.name(), self.typed.len()),
            says: of.kind().says(),
        }
    }

    // The line with this one taken.
    #[must_use]
    pub fn takes(&self, one: &Candidate) -> Edit {
        let slash = self.gives_a_slash(one.kind());
        self.place.takes(one.name(), &self.typed, slash)
    }

    // What needs no choice: the one that fits, where it is alone, and else
    // the most that all of them begin with. None where that is no more than
    // is typed, where none fits, and where there may be others.
    #[must_use]
    pub fn at_once(&self, fits: &Fits<'_>) -> Option<Edit> {
        match fits.those.as_slice() {
            _ if fits.is_cut => None,
            [] => None,
            [alone] => Some(self.takes(alone)),
            [first, others @ ..] => {
                let shared = others.iter().fold(first.name(), |shared, other| {
                    begins_alike(shared, other.name())
                });
                let is_more = fold(shared).len() > self.typed.len();
                is_more.then(|| self.place.begins(shared)).flatten()
            }
        }
    }

    // The slash of a folder whose whole name is typed, for which nothing is
    // looked up. None for any other word.
    #[must_use]
    pub fn slash(&self) -> Option<Edit> {
        (self.look == Look::Nowhere).then(|| self.place.slash())
    }

    // A link has one only where nothing but a folder will do: to another
    // command `link/` is the folder it leads to, and not the link.
    const fn gives_a_slash(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Folder) || (self.folders_only && kind.is_a_folder())
    }
}

fn begins_alike<'name>(one: &'name str, other: &str) -> &'name str {
    let both = one.char_indices().zip(other.chars());
    let ends = both
        .take_while(|((_, character), of_other)| character == of_other)
        .last();
    let ends = ends.map_or(0, |((at, character), _)| at + character.len_utf8());
    one.get(..ends).unwrap_or_default()
}
