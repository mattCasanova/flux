//! What Flux asks git, call by call: the arguments of each, and its
//! answer read. Every call is run by `ask.rs`, with its settings.
//!
//! Only commands that read are asked. Where the everyday command
//! would write, the one git keeps for scripts is asked instead: `git
//! diff` against the tree refreshes the index and writes it, so the
//! tree's side is asked of `git diff-files`, and a conflict's of
//! `git diff-index`, neither of which writes.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use flux_changes::branches::{self, Branch};
use flux_changes::diff::{self, FileDiff};
use flux_changes::filters;
use flux_changes::numstat::{self, Stats};
use flux_changes::records::{self, Unread};
use flux_changes::status::{self, Entry, Letter, Stands, Status};

use super::AskError;
use super::ask::{self, Call, Git};

/// Options for every diff: one plain unified form whatever the
/// repository's config says, and no program run to make it.
const DIFF: &[&str] = &[
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "-U3",
    "--inter-hunk-context=0",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--submodule=short",
    // git looks inside no submodule: that would run git there, under
    // the submodule's own config, which the settings here do not
    // reach (its filter drivers are not found).
    "--ignore-submodules=dirty",
];

/// Which change of a file to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// What is staged: the index against `HEAD`.
    Staged,
    /// What is in the tree and not staged: the tree against the
    /// index. For a file git does not track, the whole file; for a
    /// file in conflict, the tree against `HEAD`, markers and all.
    Tree,
}

/// The root of a repository's work tree. Only `Git::root` makes
/// one, so every other call is run where git said the work tree is,
/// and that holds the folder it was asked from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Root(PathBuf);

impl Root {
    /// The root's folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// `-- path`, or `-- from path` for a rename or a copy.
fn paths(entry: &Entry) -> Vec<OsString> {
    let mut paths = vec![OsString::from("--")];
    paths.extend(entry.from.as_ref().map(|from| ask::arg(from.as_bytes())));
    paths.push(ask::arg(entry.path.as_bytes()));
    paths
}

impl Git {
    /// The root of the repository `folder` is in. A root that does not
    /// hold `folder` (a repository whose `core.worktree` names another
    /// folder) is refused: git would list and show that folder's files.
    ///
    /// # Errors
    ///
    /// The folder is in no repository, its root does not hold it, or
    /// git could not answer: see [`AskError`].
    pub(crate) fn root(&self, folder: &Path) -> Result<Root, AskError> {
        let root = self.top_level(folder)?;
        // git gives the root with links resolved: so is the folder,
        // to compare.
        let asked = folder.canonicalize().map_err(|error| AskError::Broken {
            what: "git rev-parse",
            error: format!("{} could not be resolved: {error}", folder.display()),
        })?;
        if asked.starts_with(&root) {
            Ok(Root(root))
        } else {
            Err(AskError::RootElsewhere {
                folder: folder.to_path_buf(),
                root,
            })
        }
    }

    /// What `git rev-parse --show-toplevel` says the root is.
    fn top_level(&self, folder: &Path) -> Result<PathBuf, AskError> {
        let call = Call {
            what: "git rev-parse",
            dir: folder,
            args: args(&["rev-parse", "--show-toplevel"]),
            filters_off: &[],
            also_fine: &[],
        };
        let reply = match self.ask(&call) {
            Err(AskError::Failed { stderr, .. }) if stderr.contains("not a git repository") => {
                return Err(AskError::NotARepository(folder.to_path_buf()));
            }
            reply => reply?,
        };
        let line = reply
            .out
            .strip_suffix(b"\n")
            .filter(|line| !line.is_empty() && reply.end == records::End::Whole);
        match line {
            Some(line) => Ok(PathBuf::from(ask::arg(line))),
            None => Err(AskError::Unread(Unread::new(
                call.what,
                1,
                &reply.out,
                "not one folder",
            ))),
        }
    }

    /// The filter drivers the repository's own config names (its
    /// `.git/config`, what that includes, and a worktree's config),
    /// not the user's or the system's. Their programs are not run.
    pub(super) fn repository_filters(&self, root: &Root) -> Result<Vec<OsString>, AskError> {
        let call = Call {
            what: "git config",
            dir: root.path(),
            args: args(&[
                "config",
                "--show-scope",
                "--name-only",
                "-z",
                "--get-regexp",
                r"^filter\.",
            ]),
            filters_off: &[],
            // 1: no setting matched.
            also_fine: &[1],
        };
        let reply = self.ask(&call)?;
        if reply.end == records::End::Cut {
            // A driver left out would have its programs run.
            return Err(AskError::Unread(Unread::new(
                call.what,
                0,
                b"",
                "more filter drivers than Flux reads",
            )));
        }
        let names = filters::parse(&reply.out, reply.end).map_err(AskError::Unread)?;
        match names.iter().find(|name| name.contains(&b'=')) {
            Some(name) => Err(AskError::OddFilter(
                String::from_utf8_lossy(name).into_owned(),
            )),
            None => Ok(names.iter().map(|name| ask::arg(name)).collect()),
        }
    }

    /// What `git status` lists, the branch with it.
    ///
    /// # Errors
    ///
    /// git could not answer, or said what Flux does not read: see
    /// [`AskError`].
    #[cfg(test)]
    pub(crate) fn status(&self, root: &Root) -> Result<Status, AskError> {
        let filters = self.repository_filters(root)?;
        self.status_with(root, &filters)
    }

    pub(super) fn status_with(
        &self,
        root: &Root,
        filters_off: &[OsString],
    ) -> Result<Status, AskError> {
        let call = Call {
            what: "git status",
            dir: root.path(),
            args: args(&[
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--no-ahead-behind",
                "--untracked-files=all",
                "--find-renames",
                "--ignore-submodules=dirty",
            ]),
            filters_off,
            also_fine: &[],
        };
        let reply = self.ask(&call)?;
        status::parse(&reply.out, reply.end).map_err(AskError::Unread)
    }

    /// How many lines each file gained and lost on `side`.
    pub(super) fn numstat(
        &self,
        root: &Root,
        side: Side,
        filters_off: &[OsString],
    ) -> Result<Stats, AskError> {
        let command: &[&str] = match side {
            Side::Staged => &["diff", "--cached", "--find-renames"],
            // Renames as status finds them, so that a file status
            // lists as renamed has its count.
            Side::Tree => &["diff-files", "--find-renames"],
        };
        let mut words = args(command);
        words.extend(args(&[
            "--numstat",
            "-z",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
        ]));
        let call = Call {
            what: "git diff --numstat",
            dir: root.path(),
            args: words,
            filters_off,
            also_fine: &[],
        };
        let reply = self.ask(&call)?;
        numstat::parse(&reply.out, reply.end).map_err(AskError::Unread)
    }

    /// The repository's local branches, newest commit first, the one
    /// checked out marked. A list longer than git may print is cut,
    /// and said at warn: the branches before the cut are given.
    ///
    /// # Errors
    ///
    /// git could not answer, or said what Flux does not read: see
    /// [`AskError`].
    pub(crate) fn branches(&self, root: &Root) -> Result<Vec<Branch>, AskError> {
        let format = format!("--format={}", branches::FORMAT);
        let call = Call {
            what: "git for-each-ref",
            dir: root.path(),
            args: args(&[
                "for-each-ref",
                "--sort=-committerdate",
                &format,
                "refs/heads",
            ]),
            filters_off: &[],
            also_fine: &[],
        };
        let reply = self.ask(&call)?;
        if reply.end == records::End::Cut {
            log::warn!(
                "{}: more branches than Flux reads; the newest are listed",
                root.path().display()
            );
        }
        branches::parse(&reply.out, reply.end).map_err(AskError::Unread)
    }

    /// The diff of `entry` on `side`. A side the file has nothing on
    /// (`Staged` for a file with nothing staged) is an error: the
    /// page asked for a row it does not show.
    ///
    /// # Errors
    ///
    /// `entry` has no change on `side`, git could not answer, or said
    /// what Flux does not read: see [`AskError`].
    pub(crate) fn diff(
        &self,
        root: &Root,
        entry: &Entry,
        side: Side,
    ) -> Result<FileDiff, AskError> {
        let filters = self.repository_filters(root)?;
        let call = diff_call(entry, side, root.path(), &filters)?;
        let reply = self.ask(&call)?;
        diff::parse(&reply.out, reply.end).map_err(AskError::Unread)
    }
}

/// The call that shows `entry` on `side`.
fn diff_call<'a>(
    entry: &Entry,
    side: Side,
    root: &'a Path,
    filters_off: &'a [OsString],
) -> Result<Call<'a>, AskError> {
    let call = |what: &'static str, command: &[&str], also_fine: &'static [i32]| {
        let mut words = args(command);
        words.extend(args(DIFF));
        Call {
            what,
            dir: root,
            args: words,
            filters_off,
            also_fine,
        }
    };
    let renames = |letter: Letter| match (letter, &entry.from) {
        (Letter::Copied, Some(_)) => "--find-copies",
        _ => "--find-renames",
    };
    let nothing = || AskError::NoSuchChange(entry.path.shown());
    let mut call = match (entry.stands, side) {
        (Stands::Untracked | Stands::Ignored, Side::Tree) => {
            // git lists a repository inside this one, which it does
            // not look into, as its folder; `--no-index` would compare
            // `/dev/null` with a folder, and print nothing.
            if entry.path.as_bytes().ends_with(b"/") {
                return Err(AskError::OwnRepository(entry.path.shown()));
            }
            // 1: the files differ.
            let mut call = call("git diff --no-index", &["diff", "--no-index"], &[1]);
            call.args
                .extend([OsString::from("--"), OsString::from("/dev/null")]);
            // `./` first: `--no-index` reads a file named `-` as its
            // input, which is `/dev/null`, and would show it empty.
            let mut path = OsString::from("./");
            path.push(ask::arg(entry.path.as_bytes()));
            call.args.push(path);
            return Ok(call);
        }
        (Stands::Conflicted(_), Side::Tree) => {
            let mut call = call("git diff-index", &["diff-index", "-p"], &[]);
            call.args.push(OsString::from("HEAD"));
            call
        }
        (stands, Side::Staged) => {
            let letter = stands.staged().ok_or_else(nothing)?;
            call(
                "git diff --cached",
                &["diff", "--cached", renames(letter)],
                &[],
            )
        }
        (stands, Side::Tree) => {
            let letter = stands.changed().ok_or_else(nothing)?;
            call(
                "git diff-files",
                &["diff-files", "-p", renames(letter)],
                &[],
            )
        }
    };
    call.args.extend(paths(entry));
    Ok(call)
}
