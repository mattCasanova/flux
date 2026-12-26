use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use flux_changes::{End, Stats, Status, Totals};

use crate::ask::{Call, Git};
use crate::constants::{
    COUNTS_STAGED, COUNTS_TREE, FILTERS, NO_FILTERS, NO_WORK_TREE, ROOT, STATUS,
};
use crate::repository::Repository;
use crate::unasked::{Asked, Unasked};

// The root of a repository's work tree. Only `root` makes one, so every
// other call is run where git said the work tree is, and that holds the
// folder it was asked from.
struct Root(PathBuf);

pub(crate) fn changes(git: &Git, folder: &Path) -> Result<Option<Totals>, Unasked> {
    // Most folders are in no repository, which git's own files say
    // with no program started. What cannot be read there is git's to
    // say.
    if matches!(Repository::of(folder), Ok(None)) {
        return Ok(None);
    }
    let Some(root) = root(git, folder)? else {
        return Ok(None);
    };
    let filters = repository_filters(git, &root)?;
    let status = status(git, &root, &filters)?;
    let staged = counts(git, &root, COUNTS_STAGED, &filters)?;
    let tree = counts(git, &root, COUNTS_TREE, &filters)?;
    Ok(Some(flux_changes::totals(&status, &staged, &tree)))
}

fn root(git: &Git, folder: &Path) -> Result<Option<Root>, Unasked> {
    let call = Call {
        what: Asked::Root,
        folder,
        arguments: ROOT,
        filters_off: &[],
        also_fine: None,
    };
    let ended = git.run(&call)?;
    if NO_WORK_TREE.iter().any(|words| ended.failed_saying(words)) {
        return Ok(None);
    }
    let reply = ended.reply(&call)?;
    let line = reply.out.strip_suffix(b"\n");
    let Some(line) = line.filter(|line| !line.is_empty() && reply.end == End::Whole) else {
        return Err(Unasked::NoRoot);
    };
    let root = PathBuf::from(OsStr::from_bytes(line));
    // git gives the root with links resolved: so is the folder, to
    // compare.
    let asked = fs::canonicalize(folder).map_err(|error| Unasked::Broken {
        what: Asked::Root,
        why: error.kind(),
    })?;
    if asked.starts_with(&root) {
        Ok(Some(Root(root)))
    } else {
        Err(Unasked::RootElsewhere)
    }
}

// The filter drivers the repository's own config names (its
// `.git/config`, what that includes, and a worktree's config), not a
// person's or the system's. Their programs are not run.
fn repository_filters(git: &Git, root: &Root) -> Result<Vec<OsString>, Unasked> {
    let reply = git.ask(&Call {
        what: Asked::Filters,
        folder: &root.0,
        arguments: FILTERS,
        filters_off: &[],
        also_fine: Some(NO_FILTERS),
    })?;
    // A driver left out would have its programs run.
    if reply.end == End::Cut {
        return Err(Unasked::TooManyFilters);
    }
    let names = flux_changes::filters(&reply.out, reply.end)?;
    if names.iter().any(|name| name.contains(&b'=')) {
        return Err(Unasked::OddFilter);
    }
    let names = names.iter().map(|name| OsStr::from_bytes(name).to_owned());
    Ok(names.collect())
}

fn status(git: &Git, root: &Root, filters_off: &[OsString]) -> Result<Status, Unasked> {
    let reply = git.ask(&Call {
        what: Asked::Status,
        folder: &root.0,
        arguments: STATUS,
        filters_off,
        also_fine: None,
    })?;
    Ok(flux_changes::status(&reply.out, reply.end)?)
}

fn counts(
    git: &Git,
    root: &Root,
    arguments: &'static [&'static str],
    filters_off: &[OsString],
) -> Result<Stats, Unasked> {
    let reply = git.ask(&Call {
        what: Asked::Counts,
        folder: &root.0,
        arguments,
        filters_off,
        also_fine: None,
    })?;
    Ok(flux_changes::counts(&reply.out, reply.end)?)
}
