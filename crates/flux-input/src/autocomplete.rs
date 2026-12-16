//! Inline path autocomplete — v1 of Flux's autocomplete system.
//!
//! Triggers after a known path-taking command (cd, ls, vim, etc.).
//! Data source: `std::fs::read_dir` of the folder the typed word
//! names, a relative one taken from the shell's cwd (from OSC 7).
//! Filtering is prefix-match only — fuzzy matching via `nucleo` lands
//! in v0.3.

mod listing;
mod typed;

use std::io;
use std::path::Path;

use listing::{Vars, from_env, list_directory};

/// Commands that take path arguments — autocomplete triggers after
/// a space following one of these.
const PATH_COMMANDS: &[&str] = &[
    "cd", "ls", "cat", "less", "more", "head", "tail", "vim", "nvim", "nano", "emacs", "hx",
    "grep", "find", "rm", "cp", "mv", "touch", "mkdir", "rmdir", "open", "code", "subl",
];

/// Commands that only accept directories.
const DIR_ONLY_COMMANDS: &[&str] = &["cd"];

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
    /// What was typed before the last part of the path, byte for
    /// byte, that names the folder listed: `$HOME/` or `src/`, or
    /// nothing. An entry taken is written after it.
    raw_dir_token: String,
    /// The folder that was listed: every candidate is in it.
    listed: std::path::PathBuf,
    show_hidden: bool,
    active: bool,
}

impl Autocomplete {
    /// Whether the popup is open.
    #[must_use]
    pub const fn active(&self) -> bool {
        self.active
    }

    /// Say whether names that start with a dot are offered when no
    /// dot is typed (`[completion] show_hidden`). With a dot typed
    /// they always are. Takes effect when the popup next opens or
    /// its filter next changes.
    pub const fn set_show_hidden(&mut self, show: bool) {
        self.show_hidden = show;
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

    /// The candidates that match the typed prefix, in the order
    /// shown: all of them, however many. The menu draws as many as it
    /// has room for and scrolls.
    #[must_use]
    pub fn visible_candidates(&self) -> Vec<&Candidate> {
        self.visible
            .iter()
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

        // Still typing the command name — don't trigger. The name
        // ends after the blanks before it and its own length.
        let blanks = line.len() - line.trim_start().len();
        let first_token_end = line_start + blanks + first_token.len();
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

    /// Populate candidates for `token`, typed in the shell's folder
    /// `cwd`, and filter by what is typed of it so far.
    ///
    /// The word is read as a path: `src/lib` lists
    /// `cwd/src` for names that start `lib`, and a folder typed in
    /// full (`/tmp/sub`, `$TMPDIR`) lists that folder. A relative
    /// path is taken from `cwd`, which is `None` until the shell has
    /// said where it is.
    ///
    /// # Errors
    ///
    /// If the folder to list cannot be read, if the path is relative
    /// and `cwd` is not known, or if the token's start and cursor do
    /// not mark out a piece of its line. A partial path whose folder
    /// part does not exist is not an error: the popup stays closed.
    pub fn trigger(&mut self, cwd: Option<&Path>, token: &Token<'_>) -> io::Result<()> {
        self.trigger_with(cwd, token, &from_env)
    }

    /// [`Self::trigger`], with the variables looked up in `vars`.
    fn trigger_with(
        &mut self,
        cwd: Option<&Path>,
        token: &Token<'_>,
        vars: Vars<'_>,
    ) -> io::Result<()> {
        let Token {
            buffer,
            start,
            cursor,
            command,
        } = *token;
        self.dismiss();
        let word = buffer.get(start..cursor).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "bytes {start}..{cursor} are not a piece of the {}-byte line",
                    buffer.len()
                ),
            )
        })?;
        let Some(typed) = typed::read(word, cwd, vars)? else {
            // The folder typed is not there: no candidates.
            return Ok(());
        };
        self.all_candidates = list_directory(&typed.folder, DIR_ONLY_COMMANDS.contains(&command))?;
        self.listed = typed.folder;
        self.token_start = start;
        self.prefix = typed.prefix;
        self.raw_dir_token = typed.kept;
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
        let Some(prefix) = self.name_typed(partial) else {
            // The folder typed is no longer the one listed.
            self.dismiss();
            return false;
        };
        self.prefix = prefix.to_string();
        self.recompute_visible();
        if self.visible.is_empty() {
            self.dismiss();
            return false;
        }
        if self.selected >= self.visible.len() {
            self.selected = self.visible.len() - 1;
        }
        true
    }

    /// The start of a name in `partial`, the word as it is now: what
    /// follows the folder that was typed when the popup opened.
    /// `None` when the word no longer names that folder, so the
    /// entries listed are not its.
    fn name_typed<'p>(&self, partial: &'p str) -> Option<&'p str> {
        let kept = self.raw_dir_token.as_str();
        if kept.strip_suffix('/') == Some(partial) {
            // The folder in full, with no slash after it.
            return Some("");
        }
        partial
            .strip_prefix(kept)
            .filter(|name| !name.contains('/'))
    }

    /// The candidates whose names start with what is typed. A name
    /// that starts with a dot is among them when a dot is typed, and
    /// otherwise only if hidden names are shown: then after the
    /// others.
    fn recompute_visible(&mut self) {
        let prefix_lower = self.prefix.to_lowercase();
        let hidden_too = self.show_hidden || prefix_lower.starts_with('.');
        let matches = self
            .all_candidates
            .iter()
            .enumerate()
            .filter(|(_, cand)| cand.name.to_lowercase().starts_with(&prefix_lower));
        let (hidden, plain): (Vec<_>, Vec<_>) =
            matches.partition(|(_, cand)| cand.name.starts_with('.'));
        self.visible = plain
            .iter()
            .chain(hidden.iter().filter(|_| hidden_too))
            .map(|(index, _)| *index)
            .collect();
    }

    /// Move the choice down a row. Stops at the last.
    pub const fn select_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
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
    pub const fn cycle_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
        if max > 0 {
            self.selected = (self.selected + 1) % max;
        }
    }

    /// Step backwards with wrap-around — Shift+Tab.
    pub const fn cycle_prev(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
        if max > 0 {
            self.selected = (self.selected + max - 1) % max;
        }
    }

    /// Stand on the candidate at `index` of those shown. False if
    /// there is none there.
    pub const fn select(&mut self, index: usize) -> bool {
        if !self.active || index >= self.visible.len() {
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

    /// Number of candidates that match what is typed.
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
