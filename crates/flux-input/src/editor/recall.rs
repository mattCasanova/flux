//! Walking back through the history, and searching it.

use super::{EditKind, InputEditor, Search};
use crate::history::CommandHistory;

impl InputEditor {
    /// Recall the previous history entry. First call saves the current
    /// buffer as a draft; subsequent calls walk backward. No-op on
    /// empty history.
    pub fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        self.record(EditKind::Other);
        let new_idx = match self.history_cursor {
            None => {
                self.saved_buffer = Some(self.buffer.clone());
                self.history.end() - 1
            }
            Some(i) => {
                if i <= self.history.first() {
                    return; // already at oldest
                }
                i - 1
            }
        };
        self.history_cursor = Some(new_idx);
        if let Some(command) = self.history.get(new_idx) {
            self.buffer = command;
            self.cursor = self.buffer.len();
        }
    }

    /// Recall the next history entry. If past the end, restore the
    /// saved draft and return to "typing new command" state.
    pub fn history_next(&mut self) {
        if self.history_cursor.is_some() {
            self.record(EditKind::Other);
        }
        match self.history_cursor {
            None => {}
            Some(i) if i + 1 >= self.history.end() => {
                self.history_cursor = None;
                self.buffer = self.saved_buffer.take().unwrap_or_default();
                self.cursor = self.buffer.len();
            }
            Some(i) => {
                // The command stood on may have been dropped for age
                // (another pane ran many): then the next is the
                // oldest still kept.
                let next = (i + 1).max(self.history.first());
                self.history_cursor = Some(next);
                if let Some(command) = self.history.get(next) {
                    self.buffer = command;
                    self.cursor = self.buffer.len();
                }
            }
        }
    }

    /// The place in the history a recall stands on, or `None` when a
    /// new command is being typed.
    #[must_use]
    pub const fn history_cursor(&self) -> Option<usize> {
        self.history_cursor
    }

    /// The history this editor recalls from.
    #[must_use]
    pub const fn history(&self) -> &CommandHistory {
        &self.history
    }

    /// True when the buffer holds a recalled history entry rather than
    /// a fresh draft.
    #[must_use]
    pub const fn is_in_history_recall(&self) -> bool {
        self.history_cursor.is_some()
    }

    // --- Searching the history (Ctrl-R) ---

    /// Start searching the history for what is in the buffer (which
    /// becomes the draft to come back to). Lands on the newest match.
    pub fn search_start(&mut self) {
        if self.search.is_some() {
            return;
        }
        self.record(EditKind::Other);
        let query = if self.history_cursor.is_some() {
            String::new()
        } else {
            self.buffer.clone()
        };
        if self.saved_buffer.is_none() {
            self.saved_buffer = Some(self.buffer.clone());
        }
        self.search = Some(Search::default());
        self.search_for(query);
    }

    /// What is being searched for, while a search is on.
    #[must_use]
    pub fn search_query(&self) -> Option<&str> {
        self.search.as_ref().map(|search| search.query.as_str())
    }

    /// The commands that match, as places in the history, oldest
    /// first. Empty when no search is on.
    #[must_use]
    pub fn search_matches(&self) -> &[usize] {
        self.search
            .as_ref()
            .map_or(&[], |search| search.matches.as_slice())
    }

    /// Add to what is searched for.
    pub fn search_type(&mut self, text: &str) {
        if let Some(search) = &self.search {
            let query = format!("{}{text}", search.query);
            self.search_for(query);
        }
    }

    /// Take the last character off what is searched for.
    pub fn search_backspace(&mut self) {
        if let Some(search) = &self.search {
            let mut query = search.query.clone();
            query.pop();
            self.search_for(query);
        }
    }

    /// Move to an older (`-1`) or newer (`1`) match, stopping at the
    /// ends.
    pub fn search_step(&mut self, by: i32) {
        let Some(search) = &self.search else { return };
        let Some(at) = self
            .history_cursor
            .and_then(|at| search.matches.iter().position(|m| *m == at))
        else {
            return;
        };
        // Matches dropped for age since the search was made are no
        // longer there to stand on.
        let oldest = search
            .matches
            .partition_point(|place| *place < self.history.first());
        if oldest == search.matches.len() {
            return;
        }
        let newest = search.matches.len() - 1;
        let steps = usize::try_from(by.unsigned_abs()).unwrap_or(usize::MAX);
        let to = if by < 0 {
            at.saturating_sub(steps)
        } else {
            at.saturating_add(steps)
        }
        .clamp(oldest, newest);
        if let Some(place) = search.matches.get(to).copied() {
            self.stand_on(place);
        }
    }

    /// Leave the search with the command stood on in the buffer, to
    /// edit or run. (Esc, which puts the draft back, is
    /// [`Self::cancel_history_recall`].)
    ///
    /// False if nothing matched: then what was being typed is put
    /// back, and there is no command to edit or run.
    pub fn search_keep(&mut self) -> bool {
        if self.search.take().is_none() {
            return false;
        }
        if self.history_cursor.is_some() {
            return true;
        }
        self.buffer = self.saved_buffer.take().unwrap_or_default();
        self.cursor = self.buffer.len();
        false
    }

    /// Search for `query`: every word of it, in any order and any
    /// case, somewhere in the command. Stands on the newest match.
    fn search_for(&mut self, query: String) {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let matches = self.history.holding(&words);
        if let Some(newest) = matches.last().copied() {
            self.stand_on(newest);
        } else {
            self.history_cursor = None;
            self.buffer.clone_from(&query);
            self.cursor = self.buffer.len();
        }
        self.search = Some(Search { query, matches });
    }

    /// Put the command at `index` of the history in the buffer.
    fn stand_on(&mut self, index: usize) {
        self.history_cursor = Some(index);
        if let Some(command) = self.history.get(index) {
            self.buffer = command;
            self.cursor = self.buffer.len();
        }
    }

    /// Take the command at `place` of the history into the box as
    /// the line being typed, ending any walk or search: what a click
    /// on a row of the history panel does. False if there is no
    /// command there.
    pub fn take_from_history(&mut self, place: usize) -> bool {
        let Some(command) = self.history.get(place) else {
            return false;
        };
        self.record(EditKind::Other);
        self.leave_recall();
        self.buffer = command;
        self.cursor = self.buffer.len();
        true
    }

    /// Dismiss a history recall, restoring the saved draft.
    pub fn cancel_history_recall(&mut self) {
        if self.search.take().is_some() || self.history_cursor.is_some() {
            self.history_cursor = None;
            self.buffer = self.saved_buffer.take().unwrap_or_default();
            self.cursor = self.buffer.len();
        }
    }
}
