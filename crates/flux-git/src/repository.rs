use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::constants::{COMMON, DOT_GIT, HEAD, LEADS_TO};
use crate::error::{Unread, What, Why, of};
use crate::files::{look, read};

pub(crate) struct Repository {
    // Its own git folder, which for a worktree is not the repository's.
    git: PathBuf,
    // What `HEAD` there holds.
    pub(crate) head: Vec<u8>,
}

impl Repository {
    // The nearest `.git` at the folder or above it. None is a folder in no
    // repository, or one that has gone.
    pub(crate) fn of(folder: &Path) -> Result<Option<Self>, Unread> {
        // Where the folder really is, as git looks: what is above a link is
        // not what is above where it leads.
        let folder = match fs::canonicalize(folder) {
            Ok(folder) => folder,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(of(What::Folder)(Why::System(error.kind()))),
        };
        for above in folder.ancestors() {
            let found = match its_git(above)? {
                None => continue,
                Some(Git::Here(git)) => Self::at(git)?,
                // The file is the repository's word for where it is, so the
                // search ends with it. It is followed once: what it leads to
                // is a folder, or nothing.
                Some(Git::Led(git)) => return Self::at(git),
            };
            // A `.git` with no `HEAD` is no repository, to git either.
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    fn at(git: PathBuf) -> Result<Option<Self>, Unread> {
        let head = read(&git.join(HEAD)).map_err(of(What::Head))?;
        Ok(head.map(|head| Self { git, head }))
    }

    // Where the branches are kept: a worktree's git folder names the one it
    // shares with the others, and that name is followed once.
    pub(crate) fn common(&self) -> Result<PathBuf, Unread> {
        let said = read(&self.git.join(COMMON)).map_err(of(What::Common))?;
        said.map_or_else(
            || Ok(self.git.clone()),
            |said| {
                let to = path(&said).ok_or(Why::NotGits).map_err(of(What::Common))?;
                Ok(self.git.join(to))
            },
        )
    }
}

enum Git {
    Here(PathBuf),
    // A worktree's or a submodule's `.git` is a file that names it.
    Led(PathBuf),
}

fn its_git(folder: &Path) -> Result<Option<Git>, Unread> {
    let git = folder.join(DOT_GIT);
    let Some(about) = look(&git).map_err(of(What::DotGit))? else {
        return Ok(None);
    };
    if about.is_dir() {
        return Ok(Some(Git::Here(git)));
    }
    let said = read(&git).map_err(of(What::DotGit))?;
    said.map(|said| {
        let to = said.strip_prefix(LEADS_TO).and_then(path);
        to.map(|to| Git::Led(folder.join(to)))
            .ok_or(Why::NotGits)
            .map_err(of(What::DotGit))
    })
    .transpose()
}

fn path(said: &[u8]) -> Option<&Path> {
    let to = said.trim_ascii();
    (!to.is_empty()).then(|| Path::new(OsStr::from_bytes(to)))
}
