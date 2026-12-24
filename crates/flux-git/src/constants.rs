pub(crate) const DOT_GIT: &str = ".git";
pub(crate) const HEAD: &str = "HEAD";
// What a `.git` that is a file says before the folder it stands for.
pub(crate) const LEADS_TO: &[u8] = b"gitdir:";
// In a worktree's git folder: a file that names the repository's.
pub(crate) const COMMON: &str = "commondir";
// What `HEAD` says before the name of what it is on, and what that name
// begins with where it is a branch's.
pub(crate) const IS_ON: &[u8] = b"ref:";
pub(crate) const BRANCHES: &[u8] = b"refs/heads/";
// What `HEAD` says it is on in a repository that keeps its branches
// elsewhere (git's reftable): no branch may be called so.
pub(crate) const KEPT_ELSEWHERE: &[u8] = b".invalid";
// More than the longest path a system takes, which is the most either
// file holds.
pub(crate) const MOST_BYTES: u64 = 8 * 1024;
// A name is measured on the thread that draws, each time it is drawn. No
// system keeps a branch by one as long.
pub(crate) const MOST_NAME_BYTES: usize = 1024;
// A commit's name in full, in either of git's two hashes.
pub(crate) const COMMIT_DIGITS: [usize; 2] = [40, 64];
// The old Flux's, and git's own least.
pub(crate) const SHORT_COMMIT: usize = 7;

// Where the branches are: a file for each, and one of many.
pub(crate) const BRANCHES_FOLDER: &str = "refs/heads";
pub(crate) const PACKED: &str = "packed-refs";
// Far more than a person picks from, and files and folders alike.
pub(crate) const MOST_BRANCHES: usize = 10_000;
// Git puts the branches first in it, before what may be very many tags.
pub(crate) const MOST_PACKED_BYTES: u64 = 4 * 1024 * 1024;
// What git allows in no branch's name, and at the end of no part of one.
pub(crate) const NOT_IN_A_NAME: &[u8] = b" ~^:?*[\\";
pub(crate) const PAIRS_NOT_IN_A_NAME: [&[u8]; 2] = [b"..", b"@{"];
pub(crate) const LOCK: &[u8] = b".lock";
