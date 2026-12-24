use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::constants::{DOT_GIT, HEAD, LEADS_TO};
use crate::error::{Unread, What, Why};
use crate::files::{look, read};
use crate::head::branch_in;

// The branch the repository a folder is in is on, as the old Flux read
// it: the nearest `.git` at the folder or above it, and `HEAD` there. No
// program is run. None is a folder in no repository, or one that has
// gone.
//
// It waits on the disk for as long as the disk takes, which for a
// network's may be for ever.
pub fn branch(folder: &Path) -> Result<Option<Vec<u8>>, Unread> {
    // Where the folder really is, as git looks: what is above a link is
    // not what is above where it leads.
    let folder = match fs::canonicalize(folder) {
        Ok(folder) => folder,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(of(What::Folder)(Why::System(error.kind()))),
    };
    for above in folder.ancestors() {
        let head = match its_git(above)? {
            None => continue,
            Some(Git::Here(git)) => git.join(HEAD),
            // The file is the repository's word for where it is, so the
            // search ends with it. It is followed once: what it leads to
            // is a folder, or nothing.
            Some(Git::Led(git)) => return branch_at(&git.join(HEAD)),
        };
        // A `.git` with no `HEAD` is no repository, to git either.
        if let Some(said) = read(&head).map_err(of(What::Head))? {
            return branch_in(&said).map_err(of(What::Head));
        }
    }
    Ok(None)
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
        let to = led_to(&said).ok_or(Why::NotGits);
        to.map(|to| Git::Led(folder.join(to)))
            .map_err(of(What::DotGit))
    })
    .transpose()
}

fn led_to(said: &[u8]) -> Option<&Path> {
    let to = said.strip_prefix(LEADS_TO)?.trim_ascii();
    (!to.is_empty()).then(|| Path::new(OsStr::from_bytes(to)))
}

fn branch_at(head: &Path) -> Result<Option<Vec<u8>>, Unread> {
    let said = read(head).map_err(of(What::Head))?;
    said.map_or(Ok(None), |said| branch_in(&said).map_err(of(What::Head)))
}

const fn of(what: What) -> impl Fn(Why) -> Unread {
    move |why| Unread { what, why }
}
