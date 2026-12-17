//! Inline path autocomplete — v1 of Flux's autocomplete system.
//!
//! Triggers after a known path-taking command (cd, ls, vim, etc.).
//! Data source: `std::fs::read_dir` of the folder the typed word
//! names, a relative one taken from the shell's cwd (from OSC 7).
//! Filtering is prefix-match only — fuzzy matching via `nucleo` lands
//! in v0.3.

mod listing;
mod quoting;
mod typed;
mod words;

use std::io;
use std::path::Path;

use listing::{Vars, from_env, list_directory};
pub use quoting::{Refusal, path_as_typed};
use typed::Offer;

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
    /// A slash is written after it when it is taken.
    slash: bool,
}

impl Candidate {
    /// Whether a slash is written after the entry when it is taken:
    /// it is a folder, or a link to one offered to a command that
    /// takes only folders (`cd`). A link is otherwise written bare,
    /// as bash writes it: `rm link/` is the folder it leads to.
    #[must_use]
    pub const fn takes_slash(&self) -> bool {
        self.slash
    }
}

/// Why nothing could be offered for a word.
#[derive(Debug)]
pub enum TriggerError {
    /// A relative path was typed and the shell has not said what
    /// folder it is in (no OSC 7 yet): only a path from the root
    /// can be completed.
    ShellFolderUnknown,
    /// The folder could not be read.
    Io(io::Error),
}

impl std::fmt::Display for TriggerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ShellFolderUnknown => f.write_str(
                "this shell has not said which folder it is in; only whole paths complete",
            ),
            Self::Io(e) => write!(f, "the folder could not be read: {e}"),
        }
    }
}

impl std::error::Error for TriggerError {}

impl From<typed::ShellFolderUnknown> for TriggerError {
    fn from(_: typed::ShellFolderUnknown) -> Self {
        Self::ShellFolderUnknown
    }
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
    /// The quotes an entry taken is written in.
    context: quoting::Context,
    /// The one candidate is the word itself, a folder in full
    /// (`$TMPDIR`, `~`, `..`): taking it gives the word its slash.
    itself: bool,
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
    /// position. Returns the word for [`Self::trigger`] if yes: the
    /// cursor is in an argument of a command that takes paths. The
    /// line is read as a shell reads it (quotes, backslashes, `;`
    /// and `|`, `sudo` and the like before the command).
    #[must_use]
    pub fn should_trigger(buffer: &str, cursor: usize) -> Option<Token<'_>> {
        let Some(before) = buffer.get(..cursor) else {
            log::error!(
                "completion was asked for at byte {cursor} of a {}-byte line, which is not the start of a character",
                buffer.len()
            );
            return None;
        };
        let found = words::at_cursor(before)?;
        let command = PATH_COMMANDS
            .iter()
            .find(|known| **known == found.command)?;
        Some(Token {
            buffer,
            start: found.word.start,
            cursor,
            command,
        })
    }

    /// Populate candidates for `token`, typed in the shell's folder
    /// `cwd`, and filter by what is typed of it so far.
    ///
    /// The word is cut after its last slash: `src/lib` lists
    /// `cwd/src` for names that start `lib`, and `src` lists `cwd`
    /// for names that start `src`, the folder `src` among them. A
    /// relative path is taken from `cwd`, which is `None` until the
    /// shell has said where it is.
    ///
    /// # Errors
    ///
    /// If the folder to list cannot be read, or if the path is
    /// relative and `cwd` is not known. A word that names no folder
    /// that is there is not an error: the popup stays closed.
    pub fn trigger(&mut self, cwd: Option<&Path>, token: &Token<'_>) -> Result<(), TriggerError> {
        self.trigger_with(cwd, token, &from_env)
    }

    /// [`Self::trigger`], with the variables looked up in `vars`.
    fn trigger_with(
        &mut self,
        cwd: Option<&Path>,
        token: &Token<'_>,
        vars: Vars<'_>,
    ) -> Result<(), TriggerError> {
        self.dismiss();
        let found = token
            .buffer
            .get(..token.cursor)
            .and_then(words::at_cursor)
            .filter(|found| found.word.start == token.start);
        let Some(found) = found else {
            return Err(TriggerError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "no word of the {}-byte line starts at byte {} and ends at the cursor, byte {}",
                    token.buffer.len(),
                    token.start,
                    token.cursor
                ),
            )));
        };
        let Some(typed) = typed::read(token.buffer, &found, cwd, vars)? else {
            return Ok(());
        };
        self.token_start = token.start;
        self.context = typed.shape.context;
        match typed.shape.offer {
            Offer::Names(prefix) => {
                let dirs_only = DIR_ONLY_COMMANDS.contains(&token.command);
                self.all_candidates =
                    list_directory(&typed.folder, dirs_only).map_err(TriggerError::Io)?;
                self.prefix = prefix;
                self.raw_dir_token = typed.shape.kept;
            }
            Offer::Itself => {
                let word = token.buffer.get(token.start..token.cursor);
                self.prefix = word.map(str::to_string).ok_or_else(|| {
                    TriggerError::Io(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "the word found is not a piece of its line",
                    ))
                })?;
                self.all_candidates = vec![Candidate {
                    name: self.prefix.clone(),
                    kind: CandidateKind::Directory,
                    slash: true,
                }];
                self.itself = true;
            }
        }
        self.listed = typed.folder;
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
        // The line is read afresh: what is typed may have opened a
        // quote, or left the folder that was listed.
        let shape = buffer
            .get(..cursor)
            .and_then(words::at_cursor)
            .filter(|found| found.word.start == self.token_start && !self.itself)
            .and_then(|found| typed::shape(buffer, &found))
            .filter(|shape| shape.kept == self.raw_dir_token);
        let Some(typed::Shape {
            offer: Offer::Names(prefix),
            context,
            ..
        }) = shape
        else {
            // The word no longer names the folder listed.
            self.dismiss();
            return false;
        };
        self.context = context;
        self.prefix = prefix;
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
        let slash = if cand.takes_slash() { "/" } else { "" };
        let on_disk = if self.itself {
            self.listed.clone()
        } else {
            self.listed.join(&cand.name)
        };
        Some((
            on_disk,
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

    /// Return the bytes of the line to replace and what replaces them
    /// for the selected candidate: the word, from `token_start` to
    /// the cursor, is replaced by what was typed before its last
    /// part, byte for byte, and the candidate's name written as the
    /// shell needs it (escaped, or inside the quote that is open).
    /// What is left of the word after the cursor is replaced too
    /// when the replacement ends with it.
    #[must_use]
    pub fn commit(&self, buffer: &str, cursor: usize) -> Option<(std::ops::Range<usize>, String)> {
        if !self.active {
            return None;
        }
        let cand = self
            .visible
            .get(self.selected)
            .and_then(|&i| self.all_candidates.get(i))?;
        if self.itself {
            // The word as typed, with the slash it lacked.
            return Some((self.token_start..cursor, format!("{}/", cand.name)));
        }
        // A name that starts its word with a dash would be read as an
        // option: `./` before it says it is a file.
        let guard = if self.raw_dir_token.is_empty() && cand.name.starts_with('-') {
            "./"
        } else {
            ""
        };
        // What was typed before the name, as typed, and the name as
        // the shell must read it to mean this entry and no more.
        let name = quoting::written(
            &format!("{guard}{}", cand.name),
            cand.takes_slash(),
            self.context,
        );
        let replacement = format!("{}{name}", self.raw_dir_token);
        // What is left of the word after the cursor goes too, if it
        // is how the replacement ends.
        let rest = buffer
            .get(cursor..)
            .map(|after| quoting::rest_of_word(after, self.context.style()))
            .filter(|rest| replacement.ends_with(rest));
        let end = match rest {
            Some(rest) => cursor + rest.len(),
            None => cursor,
        };
        Some((self.token_start..end, replacement))
    }

    /// Close the popup and forget the listing.
    pub fn dismiss(&mut self) {
        self.active = false;
        self.all_candidates.clear();
        self.visible.clear();
        self.selected = 0;
        self.prefix.clear();
        self.raw_dir_token.clear();
        self.context = quoting::Context::default();
        self.itself = false;
    }
}

#[cfg(test)]
mod tests;
