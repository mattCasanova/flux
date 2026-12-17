//! What `git status --porcelain=v2 -z --branch` says of the branch
//! and of each file that is not as it was at the last commit.
//!
//! The format is git's own, kept stable for scripts (`git help
//! status`, "Porcelain Format Version 2"). Each record ends with a
//! NUL, and a path is the bytes of its name, never quoted:
//!
//! - `1 XY sub mH mI mW hH hI path`: a tracked file, changed;
//! - `2 XY sub mH mI mW hH hI Xscore path`, and the path it had
//!   before in the next record: renamed or copied;
//! - `u XY sub m1 m2 m3 mW h1 h2 h3 path`: a merge left it in
//!   conflict;
//! - `? path`, not tracked; `! path`, ignored;
//! - `# …`, a header: `# branch.oid` and `# branch.head` give the
//!   branch. git's documentation says to pass over a header one
//!   does not know, so the others (`# branch.ab`, `# stash`) are.
//!
//! `X` is what is staged (the index against `HEAD`), `Y` what is
//! changed in the tree and not staged; `.` is no change.

use super::path::GitPath;
use super::records::{self, End, Unread};

const WHAT: &str = "git status";

/// The branch, and every file git listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `None` when git gave no branch headers (`--branch` not asked).
    pub head: Option<Head>,
    /// Every file git listed, in git's order (by path).
    pub entries: Vec<Entry>,
    /// git printed more than Flux reads: some files are missing.
    pub cut: bool,
}

/// What is checked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    /// A branch with at least one commit.
    Branch(String),
    /// A branch with no commit yet.
    Unborn(String),
    /// No branch: the commit itself, its hash cut to seven
    /// characters.
    Detached(String),
}

/// One file git listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its path now.
    pub path: GitPath,
    /// The path it had before it was renamed or copied.
    pub from: Option<GitPath>,
    /// What changed of it, on which side.
    pub stands: Stands,
    /// What git says of it when it is a submodule.
    pub submodule: Option<Submodule>,
}

/// Where a file stands: what is staged of it, what is changed in the
/// tree and not staged, or both; or that git does not track it, or
/// that a merge left it in conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// A change is staged, and nothing more is changed in the tree.
    Staged(Letter),
    /// A change is in the tree, and nothing is staged.
    Changed(Letter),
    /// A change is staged, and another is in the tree.
    Both {
        /// What is staged.
        staged: Letter,
        /// What is changed in the tree besides.
        changed: Letter,
    },
    /// git does not track it.
    Untracked,
    /// git is told to pass it over.
    Ignored,
    /// A merge left it in conflict.
    Conflicted(Conflict),
}

impl Stands {
    /// What is staged, if anything.
    #[must_use]
    pub const fn staged(self) -> Option<Letter> {
        match self {
            Self::Staged(letter) | Self::Both { staged: letter, .. } => Some(letter),
            Self::Changed(_) | Self::Untracked | Self::Ignored | Self::Conflicted(_) => None,
        }
    }

    /// What is changed in the tree and not staged, if anything.
    #[must_use]
    pub const fn changed(self) -> Option<Letter> {
        match self {
            Self::Changed(letter)
            | Self::Both {
                changed: letter, ..
            } => Some(letter),
            Self::Staged(_) | Self::Untracked | Self::Ignored | Self::Conflicted(_) => None,
        }
    }
}

/// What happened to a file, on one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter {
    /// Its lines changed (`M`).
    Modified,
    /// A file became a link, or a link a file (`T`).
    TypeChanged,
    /// It is new (`A`).
    Added,
    /// It is gone (`D`).
    Deleted,
    /// It has a new path (`R`).
    Renamed,
    /// It is a copy of another file (`C`).
    Copied,
}

impl Letter {
    /// The letter git shows for it.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Modified => 'M',
            Self::TypeChanged => 'T',
            Self::Added => 'A',
            Self::Deleted => 'D',
            Self::Renamed => 'R',
            Self::Copied => 'C',
        }
    }

    const fn read(byte: u8) -> Result<Option<Self>, &'static str> {
        match byte {
            b'.' => Ok(None),
            b'M' => Ok(Some(Self::Modified)),
            b'T' => Ok(Some(Self::TypeChanged)),
            b'A' => Ok(Some(Self::Added)),
            b'D' => Ok(Some(Self::Deleted)),
            b'R' => Ok(Some(Self::Renamed)),
            b'C' => Ok(Some(Self::Copied)),
            _ => Err("a change letter git does not write"),
        }
    }
}

/// How a merge left a file in conflict, as git's two letters say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Deleted on both sides (`DD`).
    BothDeleted,
    /// Added on our side only (`AU`).
    AddedByUs,
    /// Deleted on their side, changed on ours (`UD`).
    DeletedByThem,
    /// Added on their side only (`UA`).
    AddedByThem,
    /// Deleted on our side, changed on theirs (`DU`).
    DeletedByUs,
    /// Added on both sides (`AA`).
    BothAdded,
    /// Changed on both sides (`UU`).
    BothModified,
}

impl Conflict {
    /// git's two letters for it, as `git status --short` shows them.
    #[must_use]
    pub const fn letters(self) -> &'static str {
        match self {
            Self::BothDeleted => "DD",
            Self::AddedByUs => "AU",
            Self::DeletedByThem => "UD",
            Self::AddedByThem => "UA",
            Self::DeletedByUs => "DU",
            Self::BothAdded => "AA",
            Self::BothModified => "UU",
        }
    }

    fn read(xy: &[u8]) -> Result<Self, &'static str> {
        match xy {
            b"DD" => Ok(Self::BothDeleted),
            b"AU" => Ok(Self::AddedByUs),
            b"UD" => Ok(Self::DeletedByThem),
            b"UA" => Ok(Self::AddedByThem),
            b"DU" => Ok(Self::DeletedByUs),
            b"AA" => Ok(Self::BothAdded),
            b"UU" => Ok(Self::BothModified),
            _ => Err("a kind of conflict git does not write"),
        }
    }
}

/// What git says of a submodule. With `--ignore-submodules=dirty`
/// (as Flux asks) git does not look inside one, and only the first
/// can be true.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Submodule {
    /// It has another commit checked out than the one recorded.
    pub commit_changed: bool,
    /// Files it tracks are changed.
    pub tracked_changes: bool,
    /// It holds files it does not track.
    pub untracked_files: bool,
}

impl Submodule {
    /// The `sub` field: `N...` for a file, `S` and three flags for a
    /// submodule.
    fn read(field: &[u8]) -> Result<Option<Self>, &'static str> {
        let flag = |byte: u8, set: u8| match byte {
            b'.' => Ok(false),
            _ if byte == set => Ok(true),
            _ => Err("a submodule flag git does not write"),
        };
        match field {
            b"N..." => Ok(None),
            [b'S', c, m, u] => Ok(Some(Self {
                commit_changed: flag(*c, b'C')?,
                tracked_changes: flag(*m, b'M')?,
                untracked_files: flag(*u, b'U')?,
            })),
            _ => Err("a submodule field git does not write"),
        }
    }
}

/// The branch headers as they are read, put together at the end.
#[derive(Default)]
struct Branch {
    oid: Option<String>,
    head: Option<String>,
}

impl Branch {
    /// Take in one header, the `#` gone. One that is not about the
    /// branch is passed over, as git's documentation says to.
    fn read(&mut self, header: &[u8]) -> Result<(), &'static str> {
        let header = header.strip_prefix(b" ").ok_or("no space after `#`")?;
        let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
        if let Some(oid) = header.strip_prefix(b"branch.oid ") {
            self.oid = Some(text(oid));
        } else if let Some(head) = header.strip_prefix(b"branch.head ") {
            self.head = Some(text(head));
        }
        Ok(())
    }

    fn head(self) -> Result<Option<Head>, &'static str> {
        match (self.oid, self.head) {
            (None, None) => Ok(None),
            (Some(oid), Some(head)) => match (oid.as_str(), head.as_str()) {
                ("(initial)", "(detached)") => Err("a detached head with no commit"),
                ("(initial)", _) => Ok(Some(Head::Unborn(head))),
                (_, "(detached)") => Ok(Some(Head::Detached(oid.chars().take(7).collect()))),
                _ => Ok(Some(Head::Branch(head))),
            },
            (Some(_), None) | (None, Some(_)) => {
                Err("the branch without its commit, or the commit without its branch")
            }
        }
    }
}

/// Read what `git status --porcelain=v2 -z` printed. No record is
/// passed over but the headers git says to pass over.
///
/// # Errors
///
/// A record Flux does not understand, which the error names.
pub fn parse(bytes: &[u8], end: End) -> Result<Status, Unread> {
    let mut records = records::split(bytes, 0, end, WHAT)?
        .into_iter()
        .enumerate()
        .map(|(at, record)| (at + 1, record));
    let mut branch = Branch::default();
    let mut entries = Vec::new();
    while let Some((at, record)) = records.next() {
        let unread = |why| Unread::new(WHAT, at, record, why);
        let entry = match record.split_first() {
            Some((b'1', rest)) => ordinary(rest),
            Some((b'2', rest)) => match records.next() {
                Some((_, from)) => renamed(rest, from),
                // The path it came from was cut off with the rest.
                None if end == End::Cut => break,
                None => Err("a rename with no path it came from"),
            },
            Some((b'u', rest)) => unmerged(rest),
            Some((b'?', rest)) => alone(rest, Stands::Untracked),
            Some((b'!', rest)) => alone(rest, Stands::Ignored),
            Some((b'#', rest)) => {
                branch.read(rest).map_err(unread)?;
                continue;
            }
            Some(_) | None => Err("not a kind of record git writes"),
        };
        entries.push(entry.map_err(unread)?);
    }
    let head = branch
        .head()
        .map_err(|why| Unread::new(WHAT, 0, b"# branch", why))?;
    Ok(Status {
        head,
        entries,
        cut: end == End::Cut,
    })
}

/// The fields of a record after its kind: `N` of them, the last
/// running to the end (a path, which may hold spaces).
fn fields<const N: usize>(rest: &[u8]) -> Result<[&[u8]; N], &'static str> {
    let rest = rest
        .strip_prefix(b" ")
        .ok_or("no space after the kind of record")?;
    let fields: Vec<&[u8]> = rest.splitn(N, |b| *b == b' ').collect();
    fields.try_into().map_err(|fields: Vec<&[u8]>| {
        log::debug!(
            "git status: {} fields where {N} were expected",
            fields.len()
        );
        "too few fields"
    })
}

/// Modes are octal digits; hashes are hex digits.
fn modes_and_hashes(modes: &[&[u8]], hashes: &[&[u8]]) -> Result<(), &'static str> {
    let all = |field: &&[u8], digit: fn(&u8) -> bool| !field.is_empty() && field.iter().all(digit);
    if !modes.iter().all(|m| all(m, |b| (b'0'..=b'7').contains(b))) {
        return Err("a mode that is not octal digits");
    }
    if !hashes.iter().all(|h| all(h, u8::is_ascii_hexdigit)) {
        return Err("a hash that is not hex digits");
    }
    Ok(())
}

fn path(bytes: &[u8]) -> Result<GitPath, &'static str> {
    if bytes.is_empty() {
        return Err("an empty path");
    }
    Ok(GitPath::new(bytes))
}

/// Both sides of `XY`: what is staged, what is changed in the tree.
fn sides(xy: &[u8]) -> Result<Stands, &'static str> {
    let [x, y] = xy else {
        return Err("XY is not two letters");
    };
    match (Letter::read(*x)?, Letter::read(*y)?) {
        (Some(staged), Some(changed)) => Ok(Stands::Both { staged, changed }),
        (Some(staged), None) => Ok(Stands::Staged(staged)),
        (None, Some(changed)) => Ok(Stands::Changed(changed)),
        (None, None) => Err("a change on neither side"),
    }
}

/// `1 XY sub mH mI mW hH hI path`
fn ordinary(rest: &[u8]) -> Result<Entry, &'static str> {
    let [xy, sub, m_head, m_index, m_tree, h_head, h_index, name] = fields(rest)?;
    modes_and_hashes(&[m_head, m_index, m_tree], &[h_head, h_index])?;
    Ok(Entry {
        path: path(name)?,
        from: None,
        stands: sides(xy)?,
        submodule: Submodule::read(sub)?,
    })
}

/// `2 XY sub mH mI mW hH hI Xscore path`, and `from`.
fn renamed(rest: &[u8], from: &[u8]) -> Result<Entry, &'static str> {
    let [
        xy,
        sub,
        m_head,
        m_index,
        m_tree,
        h_head,
        h_index,
        score,
        name,
    ] = fields(rest)?;
    modes_and_hashes(&[m_head, m_index, m_tree], &[h_head, h_index])?;
    let scored = matches!(
        score.split_first(),
        Some((b'R' | b'C', digits)) if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
    );
    if !scored {
        return Err("a rename's score is not R or C and a number");
    }
    Ok(Entry {
        path: path(name)?,
        from: Some(path(from)?),
        stands: sides(xy)?,
        submodule: Submodule::read(sub)?,
    })
}

/// `u XY sub m1 m2 m3 mW h1 h2 h3 path`
fn unmerged(rest: &[u8]) -> Result<Entry, &'static str> {
    let [xy, sub, m1, m2, m3, m_tree, h1, h2, h3, name] = fields(rest)?;
    modes_and_hashes(&[m1, m2, m3, m_tree], &[h1, h2, h3])?;
    Ok(Entry {
        path: path(name)?,
        from: None,
        stands: Stands::Conflicted(Conflict::read(xy)?),
        submodule: Submodule::read(sub)?,
    })
}

/// `? path` and `! path`
fn alone(rest: &[u8], stands: Stands) -> Result<Entry, &'static str> {
    let [name] = fields(rest)?;
    Ok(Entry {
        path: path(name)?,
        from: None,
        stands,
        submodule: None,
    })
}
