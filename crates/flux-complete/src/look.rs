use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use flux_words::{Piece, literal};
use thiserror::Error;

use crate::candidate::{Candidate, Kind};
use crate::constants::{HOME, SLASH};
use crate::fold::letters;

// What is to be looked up before a word can be completed, by the whole path
// of the folder it is in: so one asked in another pane, or after its shell
// has gone elsewhere, is another.
#[derive(Clone, PartialEq, Eq)]
pub enum Look {
    Folder(PathBuf),
    // Of the repository the folder is in.
    Branches(PathBuf),
    // Every name the pane's shell can run. No disk is asked: whoever holds
    // what the shell said answers by itself.
    Names,
    // Nothing: the word is a folder's whole name (`~`, `..`), and all it can
    // be given is its slash.
    Nowhere,
}

// What a word is completed by, besides the line: the two folders a path may
// be named from, and whether names that start with a dot are offered before
// the dot is typed (`[completion] show_hidden`).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Around {
    pub home: Option<PathBuf>,
    // Where the pane's shell last said it was.
    pub panes: Option<PathBuf>,
    pub hidden_too: bool,
}

// What was found for one `Look`, which serves that one and no other. It is in
// the order it is shown in from the start: that is worked out once, by whoever
// looks it up, and not at each key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    look: Look,
    candidates: Vec<Candidate>,
    is_cut: bool,
}

impl Found {
    // `is_cut` where there are more, that were not read. Branches stay as they
    // came. Paths are folders first, and then by their letters, with no regard
    // to capitals or accents.
    #[must_use]
    pub fn new(look: Look, mut candidates: Vec<Candidate>, is_cut: bool) -> Self {
        if matches!(look, Look::Folder(_)) {
            candidates.sort_by_cached_key(|one| {
                let is_no_folder = one.kind() != Kind::Folder;
                (is_no_folder, letters(one.folded()), one.name().to_owned())
            });
        }
        Self {
            look,
            candidates,
            is_cut,
        }
    }

    // The names a shell can run, by their letters. One no line can hold is
    // left out.
    #[must_use]
    pub fn of_names<'name, N>(names: N) -> Self
    where
        N: IntoIterator<Item = &'name str>,
    {
        let of = |name: &str| Candidate::of(name.as_bytes(), Kind::Command);
        let mut candidates: Vec<Candidate> = names.into_iter().filter_map(of).collect();
        candidates.sort_by(|one, other| one.name().cmp(other.name()));
        Self {
            look: Look::Names,
            candidates,
            is_cut: false,
        }
    }

    #[must_use]
    pub const fn look(&self) -> &Look {
        &self.look
    }

    #[must_use]
    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.is_cut
    }
}

// A folder is a person's, and part of what was typed.
impl Debug for Look {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Folder(_) => "Folder",
            Self::Branches(_) => "Branches",
            Self::Names => "Names",
            Self::Nowhere => "Nowhere",
        })
    }
}

impl Debug for Around {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

// Why a word is offered nothing.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Unoffered {
    // Such as inside backticks, or after a comment: a name put there might
    // be read otherwise, and run.
    #[error("it is not sure how the shell would read a name put there")]
    NotSure,
    #[error("the caret is where no path is typed")]
    NoPathGoesThere,
    #[error("none of a command's name is typed")]
    CommandsName,
    // A variable, a `$(…)`: the shell's own, which are not Flux's.
    #[error("only the shell knows what the word says")]
    HoldsAnExpansion,
    #[error("another user's home folder is not looked up")]
    AnotherUsersHome,
    #[error("the shell has not said which folder it is in")]
    PanesFolderUnknown,
    #[error("the person's home folder is not known")]
    HomeUnknown,
}

impl Around {
    // Named from the root, or it would be looked for from Flux's own folder.
    pub(crate) fn panes(&self) -> Result<&Path, Unoffered> {
        whole(self.panes.as_deref()).ok_or(Unoffered::PanesFolderUnknown)
    }

    fn home(&self) -> Result<&Path, Unoffered> {
        whole(self.home.as_deref()).ok_or(Unoffered::HomeUnknown)
    }
}

fn whole(folder: Option<&Path>) -> Option<&Path> {
    folder.filter(|folder| folder.is_absolute())
}

// The folder that is typed of a path before its last slash, that slash with
// it.
pub(crate) fn folder(typed: &[Piece], around: &Around) -> Result<PathBuf, Unoffered> {
    let is_home = is_from_home(typed)?;
    let path = literal(typed).ok_or(Unoffered::HoldsAnExpansion)?;
    if is_home {
        let of_home = path.strip_prefix(HOME).unwrap_or(&path);
        return Ok(around.home()?.join(of_home.trim_start_matches(SLASH)));
    }
    if path.starts_with(SLASH) {
        return Ok(PathBuf::from(path));
    }
    Ok(around.panes()?.join(path))
}

// Whether a word starts with the home folder's sign, typed bare: alone, or
// with a slash after it.
pub(crate) fn is_from_home(word: &[Piece]) -> Result<bool, Unoffered> {
    match word {
        [first, rest @ ..] if first.is_bare(HOME) => match literal(rest.get(..1).unwrap_or(rest)) {
            Some(next) if next.is_empty() || next.starts_with(SLASH) => Ok(true),
            Some(_) | None => Err(Unoffered::AnotherUsersHome),
        },
        _ => Ok(false),
    }
}
