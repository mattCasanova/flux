//! The rest of a past command that starts with what is typed: what
//! the input box offers after its cursor.

use super::CommandHistory;

impl CommandHistory {
    /// The rest of the newest command that starts with the whole of
    /// `typed` and is longer than it. Case counts, as it does to the
    /// shell. `None` for an empty `typed`: every command starts with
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
                .filter(|rest| !rest.is_empty())
                .map(str::to_owned)
        })
    }
}
