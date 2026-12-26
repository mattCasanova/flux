use std::time::Duration;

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

// The one program Flux starts for a repository, found on the search path
// it is handed.
pub(crate) const GIT: &str = "git";
// How long a call may take, and how much of what it prints is read. A
// very big repository can pass the first at every call: it is then said
// to have, and never shown as one with nothing changed.
pub(crate) const LIMIT: Duration = Duration::from_secs(5);
pub(crate) const MOST_OUTPUT: usize = 8 * 1024 * 1024;
// Of git's errors only the first lines are ever looked at.
pub(crate) const MOST_ERRORS: usize = 64 * 1024;
pub(crate) const READ_AT_ONCE: usize = 16 * 1024;
// How long is slept where git has written nothing new. Time is counted in
// these, so no clock is read.
pub(crate) const TICK: Duration = Duration::from_millis(1);
// A killed process ends at once, unless the system holds it in a call that
// cannot be cut short (a disk or a network that hangs). Past this many
// ticks it is left.
pub(crate) const TRIES_AFTER_A_KILL: u32 = 1000;

pub(crate) const IN_FOLDER: &str = "-C";
pub(crate) const NO_PAGER: &str = "--no-pager";
pub(crate) const SET: &str = "-c";

// Settings for every call, which outrank a repository's own config, so
// that no config can make a call run a program or write to the repository.
pub(crate) const SETTINGS: [&str; 9] = [
    // The file-system monitor is a program the config names, and status
    // and diff start it.
    "core.fsmonitor=false",
    // Hooks are where the config says, and writing the index runs
    // `post-index-change`.
    "core.hooksPath=/dev/null",
    // A program to show diffs with.
    "diff.external=",
    // Writing the untracked cache would write the index.
    "core.untrackedCache=false",
    // An object a partial clone lacks is not fetched: a fetch runs
    // `remote.<name>.uploadpack` or `core.sshCommand`. This is only the
    // policy of a protocol the config gives none of its own: a
    // repository's `protocol.file.allow=always` beats it, and
    // `GIT_ALLOW_PROTOCOL` below is what holds.
    "protocol.allow=never",
    // A bare repository is not found by walking up from a folder: one
    // among a project's files may carry any config.
    "safe.bareRepository=explicit",
    // Paths with any bytes are printed as they are.
    "core.quotepath=false",
    "core.pager=cat",
    "diff.suppressBlankEmpty=false",
];

// Set for every call, over whatever Flux was started with.
pub(crate) const ENVIRONMENT: [(&str, &str); 10] = [
    // No lock is taken for a refresh of the index that is only a help: a
    // person's own git in a pane is not refused for it.
    ("GIT_OPTIONAL_LOCKS", "0"),
    // Nothing waits for a password.
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_PAGER", "cat"),
    // A partial clone's missing objects are not fetched, whatever the
    // protocol allows (git 2.44 and later; older ones do not know it).
    ("GIT_NO_LAZY_FETCH", "1"),
    // No protocol is allowed, whatever any config says of any protocol:
    // git takes this list in place of every `protocol.*` setting. The
    // name is none a protocol can have, and not empty, which git takes
    // too. This is what holds on a git older than 2.44.
    ("GIT_ALLOW_PROTOCOL", "no_protocol"),
    // A path is a path: `*` in a file's name is no pattern.
    ("GIT_LITERAL_PATHSPECS", "1"),
    // git's messages in English, so "not a git repository" is known.
    ("LC_ALL", "C"),
    // No trace file is written. A person's config may name one, `-c`
    // cannot turn it off, and taking these away leaves the config's in
    // force: `0` turns it off.
    ("GIT_TRACE2", "0"),
    ("GIT_TRACE2_EVENT", "0"),
    ("GIT_TRACE2_PERF", "0"),
];

// Every name that begins so, in what Flux was started with, is kept from
// git but those below. Such a name may point git at another repository,
// add settings, allow a protocol or have git write a trace to a file; a
// list of the names to take off would miss the next one git adds.
pub(crate) const GITS_OWN: &[u8] = b"GIT_";
// Each says only where a person's own config is, or how far up to look
// for a repository.
pub(crate) const KEPT: [&str; 4] = [
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CEILING_DIRECTORIES",
];

// What gives a filter driver no programs.
pub(crate) const FILTER_OFF: [&str; 4] = ["clean=", "smudge=", "process=", "required=false"];
pub(crate) const FILTER: &str = "filter.";

pub(crate) const ROOT: &[&str] = &["rev-parse", "--show-toplevel"];
// What git says of a folder it has no work tree for, with `LC_ALL=C`.
pub(crate) const NO_WORK_TREE: [&[u8]; 2] =
    [b"not a git repository", b"must be run in a work tree"];
pub(crate) const FILTERS: &[&str] = &[
    "config",
    "--show-scope",
    "--name-only",
    "-z",
    "--get-regexp",
    r"^filter\.",
];
// No setting matched.
pub(crate) const NO_FILTERS: i32 = 1;
// Only commands that read are asked. git looks inside no submodule: that
// would run git there, under the submodule's own config, which the
// settings here do not reach.
pub(crate) const STATUS: &[&str] = &[
    "status",
    "--porcelain=v2",
    "-z",
    "--untracked-files=all",
    "--find-renames",
    "--ignore-submodules=dirty",
];
pub(crate) const COUNTS_STAGED: &[&str] = &[
    "diff",
    "--cached",
    "--find-renames",
    "--numstat",
    "-z",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
];
// `git diff` against the tree refreshes the index and writes it, so the
// tree's side is asked of the command git keeps for scripts, which writes
// nothing. Renames as status finds them, so a file status lists as
// renamed has its count.
pub(crate) const COUNTS_TREE: &[&str] = &[
    "diff-files",
    "--find-renames",
    "--numstat",
    "-z",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
];
