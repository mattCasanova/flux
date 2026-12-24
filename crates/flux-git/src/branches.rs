use std::collections::BTreeSet;
use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::constants::{
    BRANCHES, BRANCHES_FOLDER, COMMIT_DIGITS, LOCK, MOST_BRANCHES, MOST_NAME_BYTES,
    MOST_PACKED_BYTES, NOT_IN_A_NAME, PACKED, PAIRS_NOT_IN_A_NAME,
};
use crate::error::{Unread, What, Why, of};
use crate::files::read_start;
use crate::head::on_branch;
use crate::repository::Repository;

// A repository's branches, by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branches {
    pub branches: Vec<Branch>,
    // There may be more than were read.
    pub is_cut: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Branch {
    // Bytes, as git holds it to no encoding.
    pub name: Vec<u8>,
    // The one checked out in the folder's own worktree.
    pub is_current: bool,
}

// A branch is named by a person.
impl Debug for Branch {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Branch")
            .field("is_current", &self.is_current)
            .finish_non_exhaustive()
    }
}

// The branches of the repository a folder is in: each a file of its own, or
// a line of the one git packs them in, or both. None is a folder in no
// repository. As with `branch`, no program is run, and it waits on the disk
// for as long as the disk takes.
pub fn branches(folder: &Path) -> Result<Option<Branches>, Unread> {
    let Some(repository) = Repository::of(folder)? else {
        return Ok(None);
    };
    let common = repository.common()?;
    let mut found = Found::default();
    if let Some(top) = inside(&common, BRANCHES_FOLDER).map_err(of(What::Branches))? {
        found.read_folders(&top)?;
    }
    found.read_packed(&common.join(PACKED))?;
    let current = on_branch(&repository.head);
    let branches = found.names.into_iter().map(|name| Branch {
        is_current: current == Some(name.as_slice()),
        name,
    });
    Ok(Some(Branches {
        branches: branches.collect(),
        is_cut: found.is_cut,
    }))
}

// Where a folder of the repository's really is, once any link is followed:
// one that is not in it holds the names of something else. None where there
// is no such folder.
fn inside(common: &Path, folder: &str) -> Result<Option<PathBuf>, Why> {
    let real = |path: &Path| match fs::canonicalize(path) {
        Ok(real) => Ok(Some(real)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Why::System(error.kind())),
    };
    let (Some(top), Some(repository)) = (real(&common.join(folder))?, real(common)?) else {
        return Ok(None);
    };
    if top.starts_with(repository) {
        Ok(Some(top))
    } else {
        Err(Why::LeadsOut)
    }
}

#[derive(Default)]
struct Found {
    names: BTreeSet<Vec<u8>>,
    is_cut: bool,
}

impl Found {
    // A branch `a/b` is the file `b` in the folder `a`. A link is not
    // followed, so none goes round for ever or leads out of the repository.
    fn read_folders(&mut self, top: &Path) -> Result<(), Unread> {
        let fault = |error: std::io::Error| of(What::Branches)(Why::System(error.kind()));
        let mut seen = 0_usize;
        let mut folders = vec![(top.to_path_buf(), Vec::new())];
        while let Some((folder, before)) = folders.pop() {
            let entries = match fs::read_dir(folder) {
                Ok(entries) => entries,
                // None is made until there is a branch to put there, and one
                // goes as its last does. In a repository that keeps them in
                // a reftable it is a file, that says so.
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    continue;
                }
                Err(error) => return Err(fault(error)),
            };
            for entry in entries {
                let entry = entry.map_err(fault)?;
                if seen == MOST_BRANCHES {
                    self.is_cut = true;
                    return Ok(());
                }
                seen += 1;
                let name = [&before, entry.file_name().as_bytes()].concat();
                let kind = entry.file_type().map_err(fault)?;
                if !is_a_branchs(&name) || kind.is_symlink() {
                    continue;
                }
                if kind.is_dir() {
                    folders.push((entry.path(), [&name, b"/".as_slice()].concat()));
                } else {
                    self.names.insert(name);
                }
            }
        }
        Ok(())
    }

    // A line for each: a commit, a blank and the whole name. The rest of the
    // lines are git's own notes, and none of what is there is taken on trust.
    fn read_packed(&mut self, file: &Path) -> Result<(), Unread> {
        let read = read_start(file, MOST_PACKED_BYTES).map_err(of(What::Packed))?;
        let Some((bytes, is_cut)) = read else {
            return Ok(());
        };
        self.is_cut |= is_cut;
        // Half a last line may be another's name.
        let whole = if is_cut {
            let ends = bytes.iter().rposition(|byte| *byte == b'\n');
            bytes.get(..ends.unwrap_or_default()).unwrap_or_default()
        } else {
            &bytes
        };
        for name in whole.split(|byte| *byte == b'\n').filter_map(packed) {
            if self.names.len() >= MOST_BRANCHES {
                self.is_cut = true;
                break;
            }
            self.names.insert(name.to_vec());
        }
        Ok(())
    }
}

fn packed(line: &[u8]) -> Option<&[u8]> {
    let blank = line.iter().position(|byte| *byte == b' ')?;
    let (commit, name) = line.split_at_checked(blank)?;
    let is_a_commit =
        COMMIT_DIGITS.contains(&commit.len()) && commit.iter().all(u8::is_ascii_hexdigit);
    let name = name.trim_ascii().strip_prefix(BRANCHES)?;
    (is_a_commit && is_a_branchs(name)).then_some(name)
}

// Whether git would let a branch be called so. One it would not, put there
// by hand, may be an option to the command it is typed after.
fn is_a_branchs(name: &[u8]) -> bool {
    let is_a_part =
        |part: &[u8]| !part.is_empty() && !part.starts_with(b".") && !part.ends_with(LOCK);
    let has_a_pair = |pair: &[u8]| name.windows(pair.len()).any(|found| found == pair);
    name.len() <= MOST_NAME_BYTES
        && !name.starts_with(b"-")
        && !name.ends_with(b".")
        && !name
            .iter()
            .any(|byte| byte.is_ascii_control() || NOT_IN_A_NAME.contains(byte))
        && !PAIRS_NOT_IN_A_NAME.into_iter().any(has_a_pair)
        && name.split(|byte| *byte == b'/').all(is_a_part)
}
