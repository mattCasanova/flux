//! What every call carries, so that a repository's config cannot
//! make `git status` or `git diff` run a program or write to the
//! repository: `-c` settings, which outrank the config, and the
//! environment set and taken off.

use std::ffi::OsString;

/// `-c` settings for every call. A setting given this way outranks
/// the repository's config.
pub(super) const SETTINGS: &[&str] = &[
    // The file-system monitor is a program the config names, and
    // status and diff start it.
    "core.fsmonitor=false",
    // Hooks are where the config says. `git diff` refreshes the
    // index, and writing it runs `post-index-change`.
    "core.hooksPath=/dev/null",
    // A program to show diffs with (`--no-ext-diff` as well).
    "diff.external=",
    // Writing the untracked cache would write the index.
    "core.untrackedCache=false",
    // An object a partial clone lacks is not fetched: a fetch runs
    // `remote.<name>.uploadpack` or `core.sshCommand`.
    "protocol.allow=never",
    // A bare repository is not found by walking up from a folder: one
    // among a project's files may carry any config.
    "safe.bareRepository=explicit",
    // Paths with any bytes are printed as they are (`-z` does too).
    "core.quotepath=false",
    // Nothing is shown through a pager (`--no-pager` as well).
    "core.pager=cat",
    // An empty line around a change keeps its leading space.
    "diff.suppressBlankEmpty=false",
];

/// Environment set for every call.
pub(super) const ENV: &[(&str, &str)] = &[
    // No lock is taken for a refresh of the index that is only a
    // help: the user's own git in a pane is not refused for it.
    ("GIT_OPTIONAL_LOCKS", "0"),
    // Nothing waits for a password.
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_PAGER", "cat"),
    // A partial clone's missing objects are not fetched (git 2.44
    // and later; `protocol.allow=never` stops older ones).
    ("GIT_NO_LAZY_FETCH", "1"),
    // A path is a path: `*` or `:(exclude)` in a file's name is not
    // read as a pattern.
    ("GIT_LITERAL_PATHSPECS", "1"),
    // git's messages in English, so "not a git repository" is known.
    ("LC_ALL", "C"),
    // No trace2 file is written. The system's or the user's config
    // may name one (`trace2.eventTarget` and the like), `-c` cannot
    // turn it off, and taking these away leaves the config's in force:
    // `0` turns it off.
    ("GIT_TRACE2", "0"),
    ("GIT_TRACE2_EVENT", "0"),
    ("GIT_TRACE2_PERF", "0"),
];

/// Environment taken away: each would point git at another
/// repository or index, add settings, name a diff program, or have
/// git write a trace of the call to a file.
pub(super) const UNSET: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_ATTR_SOURCE",
    "GIT_TRACE",
];

/// `-c` settings that give each filter driver named no programs:
/// `filter.<name>.clean`, `.smudge` and `.process` empty, and
/// `.required` false. (`calls.rs` refuses a name with `=` in it,
/// which `-c` would cut short.)
pub(super) fn filters_off(names: &[OsString]) -> Vec<OsString> {
    let mut args = Vec::new();
    for name in names {
        for setting in ["clean=", "smudge=", "process=", "required=false"] {
            let mut arg = OsString::from("filter.");
            arg.push(name);
            arg.push(".");
            arg.push(setting);
            args.extend([OsString::from("-c"), arg]);
        }
    }
    args
}
