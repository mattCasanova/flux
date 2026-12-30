use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::constants::{
    BASH_HISTORY, DATA_HOME, FISH, FISH_DATA, FISH_HISTORY, FISH_SESSION, FISH_USUAL_SESSION,
    HISTFILE, USUAL_DATA, ZSH_HISTORY,
};
use crate::kind::Kind;

// Which shell wrote a file of the commands it ran: each writes its own way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrittenBy {
    Zsh,
    Bash,
    Fish,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryFile {
    pub path: PathBuf,
    pub written_by: WrittenBy,
}

// Where a shell keeps the commands it ran, by the old Flux's rule: the file
// the environment names, or its usual one in the home folder. `variable`
// says what the environment has by a name. None for a shell Flux has no
// script for: no command of its is known, and no box is over it.
//
// Only what is exported is known here. One that a person's own startup files
// set is the shell's alone, as is `/etc/zshrc`'s on a Mac, which is under
// `ZDOTDIR` where there is one.
#[must_use]
pub fn history_file<V>(program: &Path, home: Option<&Path>, variable: V) -> Option<HistoryFile>
where
    V: Fn(&str) -> Option<OsString>,
{
    let (path, written_by) = match Kind::of(program) {
        Kind::Zsh => (named_or(&variable, home, ZSH_HISTORY)?, WrittenBy::Zsh),
        Kind::Bash => (named_or(&variable, home, BASH_HISTORY)?, WrittenBy::Bash),
        Kind::Fish => (of_fish(&variable, home)?, WrittenBy::Fish),
        Kind::Plain => return None,
    };
    Some(HistoryFile { path, written_by })
}

// zsh and bash: the file `HISTFILE` names. An empty value names none, and
// one not named from the root is in whatever folder a shell is in, which is
// not known.
fn named_or<V>(variable: &V, home: Option<&Path>, usual: &str) -> Option<PathBuf>
where
    V: Fn(&str) -> Option<OsString>,
{
    match variable(HISTFILE).filter(|named| !named.is_empty()) {
        Some(named) => from_the_root(named),
        None => home.map(|home| home.join(usual)),
    }
}

fn from_the_root(named: OsString) -> Option<PathBuf> {
    Some(PathBuf::from(named)).filter(|file| file.is_absolute())
}

// fish: a file named for its session, in its folder of the person's data.
// `fish_history` names the session: an empty name keeps no file, and one
// fish would not take, or none, is the usual one.
fn of_fish<V>(variable: &V, home: Option<&Path>) -> Option<PathBuf>
where
    V: Fn(&str) -> Option<OsString>,
{
    let session = match variable(FISH_SESSION) {
        Some(named) if named.is_empty() => return None,
        Some(named) => named.into_string().ok().filter(|named| is_a_session(named)),
        None => None,
    };
    let session = session.unwrap_or_else(|| FISH.to_owned());
    let data = match variable(DATA_HOME).filter(|named| !named.is_empty()) {
        Some(named) => from_the_root(named)?,
        None => home?.join(USUAL_DATA),
    };
    Some(
        data.join(FISH_DATA)
            .join(format!("{session}{FISH_HISTORY}")),
    )
}

// What fish takes for a session's name: the name a variable may have. Its
// word for the usual one is no name.
fn is_a_session(named: &str) -> bool {
    let is_a_name = named
        .chars()
        .all(|character| character.is_alphanumeric() || character == '_');
    is_a_name && named != FISH_USUAL_SESSION
}
