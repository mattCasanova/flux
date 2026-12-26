use crate::constants::SUBMODULE_FLAGS;
use crate::error::{Unread, What, Why};
use crate::path::GitPath;
use crate::records::{self, End};

// What `git status --porcelain=v2 -z` prints: git's own format, kept
// stable for scripts (`git help status`, "Porcelain Format Version 2").
// Each record ends with a NUL, and a path is the bytes of its name, never
// quoted:
//
// - `1 XY sub mH mI mW hH hI path`: a tracked file, changed;
// - `2 XY sub mH mI mW hH hI Xscore path`, and the path it had before in
//   the next record: renamed or copied;
// - `u XY sub m1 m2 m3 mW h1 h2 h3 path`: a merge left it in conflict;
// - `? path`: not tracked;
// - `# …`: a header, which git's documentation says to pass over.
//
// `X` is what is staged (the index against `HEAD`), `Y` what is changed in
// the tree and not staged; `.` is no change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    // In git's order, which is by path.
    pub entries: Vec<Entry>,
    // git printed more than was read: some files are missing.
    pub cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: GitPath,
    // The path it had before it was renamed or copied.
    pub from: Option<GitPath>,
    pub stands: Stands,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Staged(Letter),
    // In the tree, and not staged.
    Changed(Letter),
    Both { staged: Letter, changed: Letter },
    Untracked,
    Conflicted(Conflict),
}

impl Stands {
    #[must_use]
    pub const fn staged(self) -> Option<Letter> {
        match self {
            Self::Staged(letter) | Self::Both { staged: letter, .. } => Some(letter),
            Self::Changed(_) | Self::Untracked | Self::Conflicted(_) => None,
        }
    }

    #[must_use]
    pub const fn changed(self) -> Option<Letter> {
        match self {
            Self::Changed(letter)
            | Self::Both {
                changed: letter, ..
            } => Some(letter),
            Self::Staged(_) | Self::Untracked | Self::Conflicted(_) => None,
        }
    }
}

// What happened to a file, on one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter {
    Modified,
    // A file became a link, or a link a file (`T`).
    TypeChanged,
    Added,
    Deleted,
    Renamed,
    Copied,
}

impl Letter {
    const fn read(byte: u8) -> Result<Option<Self>, Why> {
        match byte {
            b'.' => Ok(None),
            b'M' => Ok(Some(Self::Modified)),
            b'T' => Ok(Some(Self::TypeChanged)),
            b'A' => Ok(Some(Self::Added)),
            b'D' => Ok(Some(Self::Deleted)),
            b'R' => Ok(Some(Self::Renamed)),
            b'C' => Ok(Some(Self::Copied)),
            _ => Err(Why::NoSuchLetter),
        }
    }
}

// How a merge left a file, as git's two letters say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    BothDeleted,
    AddedByUs,
    DeletedByThem,
    AddedByThem,
    DeletedByUs,
    BothAdded,
    BothModified,
}

impl Conflict {
    const fn read(xy: &[u8]) -> Result<Self, Why> {
        match xy {
            b"DD" => Ok(Self::BothDeleted),
            b"AU" => Ok(Self::AddedByUs),
            b"UD" => Ok(Self::DeletedByThem),
            b"UA" => Ok(Self::AddedByThem),
            b"DU" => Ok(Self::DeletedByUs),
            b"AA" => Ok(Self::BothAdded),
            b"UU" => Ok(Self::BothModified),
            _ => Err(Why::NoSuchConflict),
        }
    }
}

// No record is passed over but the headers git says to pass over.
pub fn status(bytes: &[u8], end: End) -> Result<Status, Unread> {
    let mut records = records::split(bytes, end, What::Status)?.into_iter();
    let mut entries = Vec::new();
    while let Some((at, record)) = records.next() {
        let entry = match record.split_first() {
            Some((b'1', rest)) => ordinary(rest),
            Some((b'2', rest)) => match records.next() {
                Some((_, from)) => renamed(rest, from),
                // The path it came from was cut off with the rest.
                None if end == End::Cut => break,
                None => Err(Why::RenameFromNowhere),
            },
            Some((b'u', rest)) => unmerged(rest),
            Some((b'?', rest)) => untracked(rest),
            Some((b'#', _)) => continue,
            Some(_) | None => Err(Why::NoSuchRecord),
        };
        entries.push(entry.map_err(What::Status.unread(at))?);
    }
    Ok(Status {
        entries,
        cut: end == End::Cut,
    })
}

// The fields of a record after its kind: the last runs to the end, as it is
// a path, which may hold spaces.
fn fields<const N: usize>(rest: &[u8]) -> Result<[&[u8]; N], Why> {
    let rest = rest.strip_prefix(b" ").ok_or(Why::NoSpace)?;
    let fields: Vec<&[u8]> = rest.splitn(N, |byte| *byte == b' ').collect();
    fields.try_into().map_err(|fields: Vec<&[u8]>| {
        log::debug!(
            "git status: {} fields where {N} were expected",
            fields.len()
        );
        Why::TooFewFields
    })
}

fn modes_and_hashes(modes: &[&[u8]], hashes: &[&[u8]]) -> Result<(), Why> {
    let all = |field: &&[u8], digit: fn(&u8) -> bool| !field.is_empty() && field.iter().all(digit);
    let is_octal = |byte: &u8| (b'0'..=b'7').contains(byte);
    if !modes.iter().all(|mode| all(mode, is_octal)) {
        return Err(Why::NotAMode);
    }
    if !hashes.iter().all(|hash| all(hash, u8::is_ascii_hexdigit)) {
        return Err(Why::NotAHash);
    }
    Ok(())
}

// `N...` for a file, `S` and three flags for a submodule. Flux asks git to
// look inside none, and reads nothing of one but that it is listed.
fn submodule(field: &[u8]) -> Result<(), Why> {
    let flags = |flags: &[u8]| {
        let pairs = flags.iter().zip(SUBMODULE_FLAGS);
        flags.len() == SUBMODULE_FLAGS.len()
            && pairs
                .into_iter()
                .all(|(flag, set)| [b'.', set].contains(flag))
    };
    match field.split_first() {
        Some((b'N', b"...")) => Ok(()),
        Some((b'S', rest)) if flags(rest) => Ok(()),
        Some(_) | None => Err(Why::NoSuchSubmodule),
    }
}

fn sides(xy: &[u8]) -> Result<Stands, Why> {
    let [x, y] = xy else {
        return Err(Why::NotTwoLetters);
    };
    match (Letter::read(*x)?, Letter::read(*y)?) {
        (Some(staged), Some(changed)) => Ok(Stands::Both { staged, changed }),
        (Some(staged), None) => Ok(Stands::Staged(staged)),
        (None, Some(changed)) => Ok(Stands::Changed(changed)),
        (None, None) => Err(Why::NoChange),
    }
}

fn ordinary(rest: &[u8]) -> Result<Entry, Why> {
    let [xy, sub, m_head, m_index, m_tree, h_head, h_index, name] = fields(rest)?;
    modes_and_hashes(&[m_head, m_index, m_tree], &[h_head, h_index])?;
    submodule(sub)?;
    Ok(Entry {
        path: GitPath::new(name)?,
        from: None,
        stands: sides(xy)?,
    })
}

fn renamed(rest: &[u8], from: &[u8]) -> Result<Entry, Why> {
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
    submodule(sub)?;
    let is_scored = matches!(
        score.split_first(),
        Some((b'R' | b'C', digits)) if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
    );
    if !is_scored {
        return Err(Why::NotAScore);
    }
    Ok(Entry {
        path: GitPath::new(name)?,
        from: Some(GitPath::new(from)?),
        stands: sides(xy)?,
    })
}

fn unmerged(rest: &[u8]) -> Result<Entry, Why> {
    let [xy, sub, m1, m2, m3, m_tree, h1, h2, h3, name] = fields(rest)?;
    modes_and_hashes(&[m1, m2, m3, m_tree], &[h1, h2, h3])?;
    submodule(sub)?;
    Ok(Entry {
        path: GitPath::new(name)?,
        from: None,
        stands: Stands::Conflicted(Conflict::read(xy)?),
    })
}

fn untracked(rest: &[u8]) -> Result<Entry, Why> {
    let [name] = fields(rest)?;
    Ok(Entry {
        path: GitPath::new(name)?,
        from: None,
        stands: Stands::Untracked,
    })
}
