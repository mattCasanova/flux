//! What every call carries, so that a repository's config cannot
//! make `git status` or `git diff` run a program or write to the
//! repository: `-c` settings, which outrank the config, and the
//! environment set and taken off.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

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
    // `remote.<name>.uploadpack` or `core.sshCommand`. This is only
    // the policy of a protocol the config gives none of its own: a
    // repository's `protocol.file.allow=always` beats it, and
    // `GIT_ALLOW_PROTOCOL` below is what holds.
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
    // A partial clone's missing objects are not fetched, whatever the
    // protocol allows (git 2.44 and later; older ones do not know it).
    ("GIT_NO_LAZY_FETCH", "1"),
    // No protocol is allowed, whatever any config says of any
    // protocol: git takes this list in place of every `protocol.*`
    // setting (git(1)). The name is none a protocol can have (git
    // reads a protocol's name from a URL, of letters, digits, `+`,
    // `-` and `.`), and not empty, which git takes too (measured),
    // so no reading of an empty value can let one through. This is
    // what holds on a git older than 2.44.
    ("GIT_ALLOW_PROTOCOL", "no_protocol"),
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

/// The names starting with `GIT_` that git is handed as Flux was
/// started with them. Each says only where the user's own config is,
/// or how far up to look for a repository: a user's honest setup. (The
/// tests keep git off the owner's config with the first two.)
pub(super) const KEPT: &[&str] = &[
    // The user's config in another file than `~/.gitconfig`. It may
    // say what that file may: it is the user's. The `-c` settings
    // and `ENV` outrank it, and the filter drivers it names run, as
    // the module's doc says.
    "GIT_CONFIG_GLOBAL",
    // The same for the system's config, in place of `/etc/gitconfig`.
    "GIT_CONFIG_SYSTEM",
    // No system config: git reads less.
    "GIT_CONFIG_NOSYSTEM",
    // Folders git looks for a repository no higher than: git may
    // find none, and Flux says so; never another one.
    "GIT_CEILING_DIRECTORIES",
];

/// Of `env`, the names that start with `GIT_`; every value is
/// dropped here.
pub(super) fn git_names(env: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<OsString> {
    env.into_iter()
        .map(|(name, _)| name)
        .filter(|name| name.as_bytes().starts_with(b"GIT_"))
        .collect()
}

/// Whether the name `name`, in the environment Flux was started with,
/// is taken off git's: every name that starts with `GIT_` but those
/// [`KEPT`]. Such a name may point git at another repository, add
/// settings, allow a protocol, or have git write a trace to a file;
/// a list of the names to take off would miss the next one git adds.
pub(super) fn taken_off(name: &OsStr) -> bool {
    name.as_bytes().starts_with(b"GIT_") && !KEPT.iter().any(|kept| name == *kept)
}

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

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use std::ffi::OsString;

    use super::{git_names, taken_off};

    /// Only names that start with `GIT_` come out, and no value, even
    /// one that looks like such a name.
    #[test]
    fn the_names_that_start_with_git_are_kept_and_no_value() {
        let env = [
            ("GIT_DIR", "/a/repository/.git"),
            ("HOME", "GIT_IN_A_VALUE"),
            ("GIT_SOMETHING_NEW", "GIT_SECRET"),
            ("MY_GIT_DIR", "/elsewhere"),
            ("git_dir", "/lower"),
        ]
        .map(|(name, value)| (OsString::from(name), OsString::from(value)));
        assert_eq!(git_names(env), ["GIT_DIR", "GIT_SOMETHING_NEW"]);
    }

    #[test]
    fn every_name_that_starts_with_git_is_taken_off_but_those_kept() {
        let off = |name: &[u8]| taken_off(OsStr::from_bytes(name));
        for name in [
            &b"GIT_DIR"[..],
            b"GIT_",
            b"GIT_SOMETHING_NEW",
            b"GIT_CONFIG",
            b"GIT_CONFIG_GLOBALS",
            b"GIT_\xff",
        ] {
            assert!(off(name), "{}", String::from_utf8_lossy(name));
        }
        for name in [
            &b"GIT_CONFIG_GLOBAL"[..],
            b"GIT_CONFIG_SYSTEM",
            b"GIT_CONFIG_NOSYSTEM",
            b"GIT_CEILING_DIRECTORIES",
            b"GIT",
            b"git_dir",
            b"MY_GIT_DIR",
            b"HOME",
        ] {
            assert!(!off(name), "{}", String::from_utf8_lossy(name));
        }
    }
}
