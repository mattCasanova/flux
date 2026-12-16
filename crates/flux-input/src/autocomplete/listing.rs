//! What a folder holds, as candidates, and the path a typed word
//! names once `~` and variables are filled in.

use std::fs;
use std::io;
use std::path::Path;

use super::{Candidate, CandidateKind};

/// What a variable holds, by its name; `None` for one that is not
/// set.
pub(super) type Vars<'a> = &'a dyn Fn(&str) -> Option<String>;

/// What the variable `name` holds in Flux's own environment, which
/// the shell was started with.
pub(super) fn from_env(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => {
            log::warn!("${name} does not hold text, so it is left as typed");
            None
        }
    }
}

/// Whether `input` starts with `~name`: another user's home folder,
/// which Flux does not look up (that is the password database's to
/// say). `~` alone and `~/…` are the user's own.
pub(super) fn names_another_user(input: &str) -> bool {
    input
        .strip_prefix('~')
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
}

/// Expand `~` and `$VAR` / `${VAR}` in a path string. `~` is the
/// home folder only alone or before a slash; `~name` is left as
/// typed.
pub(super) fn expand_shell_vars(input: &str, vars: Vars<'_>) -> String {
    let mut result = input.to_string();

    // Expand ~ at the start to the home directory.
    if result.starts_with('~')
        && !names_another_user(input)
        && let Some(home) = dirs::home_dir()
    {
        result = result.replacen('~', &home.to_string_lossy(), 1);
    }

    // Expand $VAR and ${VAR} patterns.
    let mut output = String::with_capacity(result.len());
    let mut chars = result.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '$' {
            let braced = chars.peek() == Some(&'{');
            if braced {
                chars.next(); // consume '{'
            }
            let mut var_name = String::new();
            while let Some(&c) = chars.peek() {
                if braced {
                    if c == '}' {
                        chars.next();
                        break;
                    }
                } else if !c.is_alphanumeric() && c != '_' {
                    break;
                }
                var_name.push(c);
                chars.next();
            }
            if let Some(val) = vars(&var_name) {
                output.push_str(&val);
            } else {
                // Unknown var — leave as-is.
                output.push('$');
                if braced {
                    output.push('{');
                }
                output.push_str(&var_name);
                if braced {
                    output.push('}');
                }
            }
        } else {
            output.push(ch);
        }
    }
    output
}

/// List directory entries, sorted: directories first, then files,
/// then symlinks — alphabetical within each group. Names that start
/// with a dot are listed with the rest: which of them are offered is
/// for the filter to say (`Autocomplete::recompute_visible`). `.` and
/// `..` are never listed: `read_dir` leaves them out. `dirs_only` filters to directories when
/// true.
pub(super) fn list_directory(cwd: &Path, dirs_only: bool) -> io::Result<Vec<Candidate>> {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(cwd)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let metadata = entry.metadata().ok();
        let kind = match metadata {
            Some(m) if m.is_dir() => CandidateKind::Directory,
            Some(m) if m.is_symlink() => CandidateKind::Symlink,
            Some(m) if m.is_file() => CandidateKind::File,
            _ => CandidateKind::Other,
        };
        if dirs_only && kind != CandidateKind::Directory {
            continue;
        }
        candidates.push(Candidate { name, kind });
    }
    candidates.sort_by(|a, b| {
        let rank = |k: CandidateKind| match k {
            CandidateKind::Directory => 0,
            CandidateKind::File => 1,
            CandidateKind::Symlink => 2,
            CandidateKind::Other => 3,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(candidates)
}
