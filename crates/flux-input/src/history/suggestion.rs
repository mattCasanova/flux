//! The rest of a past command that starts with what is typed: what
//! the input box offers after its cursor.

use flux_types::cells;

use super::CommandHistory;

impl CommandHistory {
    /// The rest of the newest command that starts with the whole of
    /// `typed` and goes on from a whole character after it (see
    /// [`goes_on_after`]). Case counts, as it does to the shell.
    /// `None` for an empty `typed`: every command starts with
    /// nothing, and none is asked for yet.
    ///
    /// Unlike [`Self::holding`], which finds words in any order and
    /// any case, this reads from the start: `status` typed is not
    /// offered anything of `git status`.
    #[must_use]
    pub(crate) fn suggestion_for(&self, typed: &str) -> Option<String> {
        if typed.is_empty() {
            return None;
        }
        self.store().entries.iter().rev().find_map(|entry| {
            entry
                .command
                .strip_prefix(typed)
                .filter(|rest| goes_on_after(rest))
                .map(str::to_owned)
        })
    }
}

/// Whether `rest`, what a command holds past the text typed, goes on
/// from a whole character: it is not empty, and its first character
/// takes a cell. One of no width (a combining accent, a joiner, a
/// variation selector) is part of the last character typed, so the
/// typed text ends inside a character of that command.
fn goes_on_after(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|first| cells::char_cells(first) > 0)
}
