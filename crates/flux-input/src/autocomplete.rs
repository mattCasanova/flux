//! Inline path autocomplete — v1 of Flux's autocomplete system.
//!
//! Triggers after a known path-taking command (cd, ls, vim, etc.).
//! Data source: `std::fs::read_dir` of the shell's cwd (from OSC 7).
//! Filtering is prefix-match only — fuzzy matching via `nucleo` lands
//! in v0.3.

mod listing;

use std::io;
use std::path::Path;

use listing::{expand_shell_vars, list_directory};

/// Commands that take path arguments — autocomplete triggers after
/// a space following one of these.
const PATH_COMMANDS: &[&str] = &[
    "cd", "ls", "cat", "less", "more", "head", "tail", "vim", "nvim", "nano", "emacs", "hx",
    "grep", "find", "rm", "cp", "mv", "touch", "mkdir", "rmdir", "open", "code", "subl",
];

/// Commands that only accept directories.
const DIR_ONLY_COMMANDS: &[&str] = &["cd"];

const MAX_VISIBLE: usize = 12;

/// An entry of the listed folder that the popup can offer.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// The entry's file name alone, with no folder before it and no
    /// trailing slash.
    pub name: String,
    /// What the entry is on disk.
    pub kind: CandidateKind,
}

/// What a candidate is on disk. Decides its icon and color, and
/// whether a slash follows its name when it is taken.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CandidateKind {
    /// A folder.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link, wherever it leads.
    Symlink,
    /// Anything else (a socket, a device), or an entry whose kind
    /// could not be read.
    Other,
}

/// A word to complete: where it is in the line being typed, and the
/// command it is typed after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    /// The line being typed.
    pub buffer: &'a str,
    /// The byte of the line the word starts at.
    pub start: usize,
    /// The byte the cursor is at: where the word ends so far.
    pub cursor: usize,
    /// The command it is an argument of: `cd` is offered folders only.
    pub command: &'a str,
}

/// The path-completion popup for one input bar: the folder's
/// entries, the ones that match what is typed, and the chosen row.
#[derive(Debug, Default)]
pub struct Autocomplete {
    all_candidates: Vec<Candidate>,
    /// Indices into `all_candidates` that match the current prefix.
    visible: Vec<usize>,
    selected: usize,
    /// Byte offset in the editor buffer where the partial token starts.
    token_start: usize,
    prefix: String,
    /// The raw token from the buffer that resolved to the directory we
    /// listed. E.g., `$HOME/` or `src/`. Used by `commit` to build the
    /// full replacement path since the raw buffer contains unexpanded
    /// vars that `rfind('/')` can't split correctly.
    raw_dir_token: String,
    /// The folder that was listed: every candidate is in it.
    listed: std::path::PathBuf,
    active: bool,
}

impl Autocomplete {
    /// Whether the popup is open.
    #[must_use]
    pub const fn active(&self) -> bool {
        self.active
    }

    /// Index of the chosen row among `visible_candidates`, from 0.
    #[must_use]
    pub const fn selected_index(&self) -> usize {
        self.selected
    }

    /// Byte offset in the editor buffer where the token being
    /// completed starts.
    #[must_use]
    pub const fn token_start(&self) -> usize {
        self.token_start
    }

    /// The candidates that match the typed prefix, in the order shown.
    /// At most `MAX_VISIBLE` (12) of them.
    #[must_use]
    pub fn visible_candidates(&self) -> Vec<&Candidate> {
        self.visible
            .iter()
            .take(MAX_VISIBLE)
            .filter_map(|&i| self.all_candidates.get(i))
            .collect()
    }

    /// Check if autocomplete should trigger at the current cursor
    /// position. Returns the word for [`Self::trigger`] if yes.
    #[must_use]
    pub fn should_trigger(buffer: &str, cursor: usize) -> Option<Token<'_>> {
        let Some(before) = buffer.get(..cursor) else {
            log::error!(
                "completion was asked for at byte {cursor} of a {}-byte line, which is not the start of a character",
                buffer.len()
            );
            return None;
        };
        let line = before.rsplit_once('\n').map_or(before, |(_, line)| line);
        let line_start = before.len() - line.len();
        let first_token = line.split_whitespace().next()?;
        if !PATH_COMMANDS.contains(&first_token) {
            return None;
        }

        // The token starts after the last whitespace character, which
        // may be longer than one byte.
        let partial_start = before
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(line_start, |(i, c)| i + c.len_utf8());

        // Still typing the command name — don't trigger.
        let first_token_end = line_start + first_token.len();
        if partial_start <= first_token_end {
            return None;
        }

        Some(Token {
            buffer,
            start: partial_start,
            cursor,
            command: first_token,
        })
    }

    /// Populate candidates from `cwd` and filter by what is typed of
    /// `token` so far.
    ///
    /// If the partial token contains `/` (e.g., `src/lib`), the
    /// directory portion is resolved relative to `cwd` and we list
    /// that subdirectory instead. The prefix becomes just the filename
    /// part after the last `/`.
    ///
    /// # Errors
    ///
    /// If the folder to list cannot be read, or if the token's start
    /// and cursor do not mark out a piece of its line. A partial path
    /// whose folder part does not exist is not an error: the popup
    /// stays closed.
    pub fn trigger(&mut self, cwd: &Path, token: &Token<'_>) -> io::Result<()> {
        let Token {
            buffer,
            start: token_start,
            cursor,
            command,
        } = *token;
        let dirs_only = DIR_ONLY_COMMANDS.contains(&command);
        let raw_partial = buffer.get(token_start..cursor).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "bytes {token_start}..{cursor} are not a piece of the {}-byte line",
                    buffer.len()
                ),
            )
        })?;

        // Expand ~ and $ENV_VARS before resolving the path.
        let mut expanded = expand_shell_vars(raw_partial);
        // If expansion produced a directory path without a trailing /,
        // append it so the path splitter treats it as a complete dir.
        let expansion_added_slash = !expanded.ends_with('/') && Path::new(&expanded).is_dir();
        if expansion_added_slash {
            expanded.push('/');
        }
        let partial = &expanded;

        // Resolve subdirectory paths: "src/lib" → list "cwd/src", prefix "lib"
        let (list_dir, prefix) = if let Some((dir_part, file_part)) = partial
            .rfind('/')
            .and_then(|last_slash| partial.split_at_checked(last_slash + 1))
        {
            let resolved = if Path::new(dir_part).is_absolute() {
                std::path::PathBuf::from(dir_part)
            } else {
                cwd.join(dir_part)
            };
            if resolved.is_dir() {
                (resolved, file_part.to_string())
            } else {
                // Path doesn't exist — no candidates.
                self.active = false;
                return Ok(());
            }
        } else {
            (cwd.to_path_buf(), partial.clone())
        };

        self.all_candidates = list_directory(&list_dir, dirs_only)?;
        self.listed = list_dir;
        self.token_start = token_start;
        self.prefix = prefix;
        // Build the raw directory token for commit — the unexpanded
        // text that maps to the directory we listed.
        self.raw_dir_token = if let Some(dir) = raw_partial
            .rfind('/')
            .and_then(|last_slash| raw_partial.get(..=last_slash))
        {
            dir.to_string()
        } else if expansion_added_slash {
            // Expansion resolved to a dir (e.g., $HOME → /Users/matt/).
            // The raw token IS the directory — append / for commit.
            format!("{raw_partial}/")
        } else {
            String::new()
        };
        self.selected = 0;
        self.recompute_visible();
        self.active = !self.visible.is_empty();
        Ok(())
    }

    /// Update the filter after a keystroke. Returns `false` if the
    /// popup should dismiss (no matches or backspaced past token start).
    pub fn update_filter(&mut self, buffer: &str, cursor: usize) -> bool {
        if !self.active {
            return false;
        }
        if cursor < self.token_start {
            self.dismiss();
            return false;
        }
        let Some(partial) = buffer.get(self.token_start..cursor) else {
            log::error!(
                "the token being completed is bytes {}..{cursor}, which are not a piece of the {}-byte line; the popup is closed",
                self.token_start,
                buffer.len()
            );
            self.dismiss();
            return false;
        };
        // Use only the part after the last `/` as the prefix filter,
        // since candidates are filenames within the resolved directory.
        self.prefix = partial
            .rsplit_once('/')
            .map_or(partial, |(_, file)| file)
            .to_string();
        self.recompute_visible();
        if self.visible.is_empty() {
            self.dismiss();
            return false;
        }
        if self.selected >= self.visible.len().min(MAX_VISIBLE) {
            self.selected = self.visible.len().min(MAX_VISIBLE) - 1;
        }
        true
    }

    fn recompute_visible(&mut self) {
        self.visible.clear();
        let prefix_lower = self.prefix.to_lowercase();
        for (i, cand) in self.all_candidates.iter().enumerate() {
            if cand.name.to_lowercase().starts_with(&prefix_lower) {
                self.visible.push(i);
            }
        }
    }

    /// Move the choice down a row. Stops at the last row shown.
    pub fn select_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len().min(MAX_VISIBLE);
        if self.selected + 1 < max {
            self.selected += 1;
        }
    }

    /// Move the choice up a row. Stops at the first.
    pub const fn select_prev(&mut self) {
        if !self.active {
            return;
        }
        self.selected = self.selected.saturating_sub(1);
    }

    /// Advance with wrap-around — Tab-cycling through the menu.
    pub fn cycle_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len().min(MAX_VISIBLE);
        if max > 0 {
            self.selected = (self.selected + 1) % max;
        }
    }

    /// Step backwards with wrap-around — Shift+Tab.
    pub fn cycle_prev(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len().min(MAX_VISIBLE);
        if max > 0 {
            self.selected = (self.selected + max - 1) % max;
        }
    }

    /// Stand on the candidate at `index` of those shown. False if
    /// there is none there.
    pub fn select(&mut self, index: usize) -> bool {
        if !self.active || index >= self.visible.len().min(MAX_VISIBLE) {
            return false;
        }
        self.selected = index;
        true
    }

    /// The candidate stood on: where it is on disk, and its path as
    /// it will be typed (`src/lib.rs`, `$HOME/Documents/`).
    #[must_use]
    pub fn selected_path(&self) -> Option<(std::path::PathBuf, String)> {
        if !self.active {
            return None;
        }
        let cand = self
            .visible
            .get(self.selected)
            .and_then(|&i| self.all_candidates.get(i))?;
        let slash = if cand.kind == CandidateKind::Directory {
            "/"
        } else {
            ""
        };
        Some((
            self.listed.join(&cand.name),
            format!("{}{}{slash}", self.raw_dir_token, cand.name),
        ))
    }

    /// The folder whose entries are on offer.
    #[must_use]
    pub fn listed(&self) -> &Path {
        &self.listed
    }

    /// Number of candidates currently shown.
    #[must_use]
    pub const fn visible_len(&self) -> usize {
        self.visible.len()
    }

    /// Return `(replace_start, replacement)` for the selected candidate.
    /// Replaces the entire token (from `token_start`) with the raw
    /// directory prefix + candidate name. This correctly handles
    /// expanded vars like `$HOME/Documents/`.
    #[must_use]
    pub fn commit(&self, _buffer: &str, _cursor: usize) -> Option<(usize, String)> {
        if !self.active {
            return None;
        }
        let cand = self
            .visible
            .get(self.selected)
            .and_then(|&i| self.all_candidates.get(i))?;
        let name = match cand.kind {
            CandidateKind::Directory => format!("{}/", cand.name),
            CandidateKind::File | CandidateKind::Symlink | CandidateKind::Other => {
                cand.name.clone()
            }
        };
        // Build full replacement: raw dir token + candidate name.
        // E.g., "$HOME/" + "Documents/" or "src/flux/" + "lib.rs"
        let replacement = format!("{}{}", self.raw_dir_token, name);
        Some((self.token_start, replacement))
    }

    /// Close the popup and forget the listing.
    pub fn dismiss(&mut self) {
        self.active = false;
        self.all_candidates.clear();
        self.visible.clear();
        self.selected = 0;
        self.prefix.clear();
        self.raw_dir_token.clear();
    }
}

#[cfg(test)]
mod tests;
