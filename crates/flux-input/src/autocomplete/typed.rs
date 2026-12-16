//! A typed word read as a path: the folder whose entries are on
//! offer, the part of the word that is kept as typed, and the start
//! of the name to match.

use std::path::{Path, PathBuf};

use super::listing::Vars;
use super::quoting::Context;
use super::words::{Found, Part, Piece, Quote, Word};

/// What Tab offers for a word.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Offer {
    /// The entries of the folder whose names start with this.
    Names(String),
    /// The word itself, which is a folder in full but not a name to
    /// match (`$TMPDIR`, `~`, `..`): it is given its slash.
    Itself,
}

/// How a word is cut: what is kept, what is matched, and how a name
/// is to be written after what is kept. Known from the line alone.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Shape {
    /// What was typed before the last part of the path, byte for
    /// byte: quotes, backslashes, `~` and variables as they are.
    /// Empty, or ending in a slash.
    pub(super) kept: String,
    pub(super) offer: Offer,
    /// The quotes a name is written in.
    pub(super) context: Context,
}

/// A typed word, read as a path.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Typed {
    /// The folder to list; for [`Offer::Itself`], the folder the
    /// word is.
    pub(super) folder: PathBuf,
    pub(super) shape: Shape,
}

/// A relative path was typed and the shell has not said what folder
/// it is in.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ShellFolderUnknown;

/// Whether the word starts with `~` as the shell reads it: unquoted,
/// and alone or before a slash (the home folder), or before a name
/// (another user's, which Flux does not look up: that is the
/// password database's to say).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tilde {
    No,
    Home,
    AnotherUser,
}

fn tilde(pieces: &[Piece]) -> Tilde {
    let bare = |piece: &Piece| {
        piece.part == Part::Char('~') && piece.quote == Quote::None && !piece.escaped
    };
    match pieces {
        [first] if bare(first) => Tilde::Home,
        [first, next, ..] if bare(first) => {
            if next.part == Part::Char('/') {
                Tilde::Home
            } else {
                Tilde::AnotherUser
            }
        }
        _ => Tilde::No,
    }
}

/// The word's pieces before and after its last slash.
fn cut(word: &Word) -> (&[Piece], &[Piece]) {
    let pieces = word.pieces.as_slice();
    match word.cut.and_then(|cut| pieces.split_at_checked(cut.pieces)) {
        Some(parts) => parts,
        None => (&[], pieces),
    }
}

/// How the word `found` in `line` is cut. `None` for `~name`.
///
/// The word is cut after its last slash: before it the folder, kept
/// as typed; after it the start of a name. A last part that is not
/// a name to match (it holds a variable, or is `~` or `..`) makes
/// the whole word the thing on offer.
pub(super) fn shape(line: &str, found: &Found) -> Option<Shape> {
    let pieces = found.word.pieces.as_slice();
    let home = tilde(pieces);
    if home == Tilde::AnotherUser {
        return None;
    }
    let (head, tail) = cut(&found.word);
    let literal: Option<String> = tail
        .iter()
        .map(|piece| match piece.part {
            Part::Char(c) => Some(c),
            Part::Var(_) | Part::NoVar => None,
        })
        .collect();
    let offer = match literal {
        Some(name) if name != ".." && !(home == Tilde::Home && head.is_empty()) => {
            Offer::Names(name)
        }
        Some(_) | None => Offer::Itself,
    };
    let (kept_end, at_name) = match found.word.cut {
        Some(cut) => (cut.end, cut.quote),
        None => (found.word.start, Quote::None),
    };
    let Some(kept) = line.get(found.word.start..kept_end) else {
        log::error!(
            "the word being completed is cut at bytes {}..{kept_end}, which are not a piece of the {}-byte line; nothing is offered",
            found.word.start,
            line.len()
        );
        return None;
    };
    Some(Shape {
        kept: kept.to_string(),
        offer,
        context: Context {
            at_name,
            at_cursor: found.open,
        },
    })
}

/// Read the word `found` in `line` as typed in the shell's folder
/// `cwd`. `None` when it names no folder that is there: the folder
/// part does not exist, a variable in it is not set or is empty, or
/// it holds a `$` form that is not a plain variable.
///
/// # Errors
///
/// If the word is not a path from the root and the shell's folder is
/// not known.
pub(super) fn read(
    line: &str,
    found: &Found,
    cwd: Option<&Path>,
    vars: Vars<'_>,
) -> Result<Option<Typed>, ShellFolderUnknown> {
    let Some(shape) = shape(line, found) else {
        return Ok(None);
    };
    let pieces = found.word.pieces.as_slice();
    let named = match shape.offer {
        Offer::Names(_) => cut(&found.word).0,
        Offer::Itself => pieces,
    };
    let Some(value) = value(named, vars) else {
        return Ok(None);
    };
    let folder = place(&value, cwd)?;
    Ok(is_folder(&folder).then_some(Typed { folder, shape }))
}

/// What `pieces` say once `~` and variables are filled in. `None`
/// when a variable is not set or is empty (the shell would read the
/// rest from the root, or from its own folder), or is a `$` form
/// whose value is the shell's to say.
fn value(pieces: &[Piece], vars: Vars<'_>) -> Option<String> {
    let mut out = String::new();
    let home = tilde(pieces) == Tilde::Home;
    if home {
        out.push_str(&super::listing::home()?.to_string_lossy());
    }
    for piece in pieces.iter().skip(usize::from(home)) {
        match &piece.part {
            Part::Char(c) => out.push(*c),
            Part::Var(name) => out.push_str(&vars(name).filter(|held| !held.is_empty())?),
            Part::NoVar => return None,
        }
    }
    Some(out)
}

/// Where `value` is on disk: a relative path taken from the shell's
/// folder, never from Flux's own.
fn place(value: &str, cwd: Option<&Path>) -> Result<PathBuf, ShellFolderUnknown> {
    let path = Path::new(value);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let cwd = cwd.ok_or(ShellFolderUnknown)?;
    Ok(if value.is_empty() {
        cwd.to_path_buf()
    } else {
        cwd.join(path)
    })
}

/// Whether `path` is a folder, a link to one included. One that
/// cannot be looked at (not one that is simply not there) is said
/// in the log.
fn is_folder(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(found) => found.is_dir(),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            false
        }
        Err(e) => {
            log::warn!(
                "{} cannot be looked at, so nothing in it is offered: {e}",
                path.display()
            );
            false
        }
    }
}
