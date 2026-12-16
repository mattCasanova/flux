//! Input editor — a text buffer with cursor, history, and fine-grained
//! edit operations driven by the app.
//!
//! On Enter, the app calls [`InputEditor::take_line`] to extract the
//! composed command, append it to history, and forward it to the PTY.

use crate::history::CommandHistory;

/// Editable text buffer with command history navigation.
///
/// The cursor is tracked as a byte offset into `buffer` and is always kept
/// on a character boundary. All mutating methods leave the buffer in a
/// valid UTF-8 state.
#[derive(Debug, Default)]
pub struct InputEditor {
    buffer: String,
    /// Cursor position as a byte offset into `buffer`.
    cursor: usize,
    history: CommandHistory,
    /// `None` = typing a new command. `Some(i)` = recalled history entry.
    history_cursor: Option<usize>,
    /// Saved draft when navigating into history. Restored when the user
    /// moves past the end of history.
    saved_buffer: Option<String>,
    /// A search of the history in progress (Ctrl-R): what has been
    /// typed to narrow it, and the commands that match (places in the
    /// history, oldest first, a command run many times counted once).
    search: Option<Search>,
    /// Undo/redo (F17): snapshots of `(buffer, cursor)` taken before
    /// each edit group. See [`EditKind`] for how keystrokes coalesce.
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    last_edit: EditKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Search {
    query: String,
    matches: Vec<usize>,
}

/// One undo step: the buffer and cursor as they were before an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    buffer: String,
    cursor: usize,
}

/// How an edit coalesces with the one before it. Typing a word (and
/// its trailing spaces) is one undo step; a run of backspaces is one
/// step; everything else — paste, autocomplete, clear, newline,
/// history recall — is its own step. Cursor movement ends a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum EditKind {
    #[default]
    None,
    TypeWord,
    TypeSpace,
    Backspace,
    DeleteForward,
    Other,
}

impl EditKind {
    /// Does an edit of `self` join the open group of kind `prev`?
    const fn coalesces_with(self, prev: Self) -> bool {
        matches!(
            (prev, self),
            (Self::TypeWord, Self::TypeWord | Self::TypeSpace)
                | (Self::TypeSpace, Self::TypeSpace)
                | (Self::Backspace, Self::Backspace)
                | (Self::DeleteForward, Self::DeleteForward)
        )
    }
}

impl InputEditor {
    /// An empty editor with an empty in-memory history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct with a pre-loaded history store.
    #[must_use]
    pub fn with_history(history: CommandHistory) -> Self {
        Self {
            history,
            ..Self::default()
        }
    }

    /// The text typed so far.
    #[must_use]
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// Byte offset of the cursor.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Call before mutating the buffer: opens a new undo group unless
    /// `kind` coalesces with the current one. Any edit clears redo.
    fn record(&mut self, kind: EditKind) {
        self.redo_stack.clear();
        if !kind.coalesces_with(self.last_edit) {
            self.undo_stack.push(Snapshot {
                buffer: self.buffer.clone(),
                cursor: self.cursor,
            });
        }
        self.last_edit = kind;
    }

    /// Cursor movement ends the current edit group without recording.
    const fn break_group(&mut self) {
        self.last_edit = EditKind::None;
    }

    /// Undo the last edit group. Returns false when there is nothing
    /// to undo.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(Snapshot {
            buffer: std::mem::replace(&mut self.buffer, snapshot.buffer),
            cursor: std::mem::replace(&mut self.cursor, snapshot.cursor),
        });
        self.last_edit = EditKind::None;
        self.leave_recall();
        true
    }

    /// Redo the last undone group. Returns false when there is nothing
    /// to redo.
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(Snapshot {
            buffer: std::mem::replace(&mut self.buffer, snapshot.buffer),
            cursor: std::mem::replace(&mut self.cursor, snapshot.cursor),
        });
        self.last_edit = EditKind::None;
        self.leave_recall();
        true
    }

    /// Replace the byte range `[start, end)` with `replacement`.
    /// Cursor is placed at `start + replacement.len()`.
    ///
    /// A range that is not a piece of the buffer (past its end,
    /// backwards, or cutting a character in two) is a bug in the
    /// caller: it is written to the log as an error and nothing is
    /// changed.
    pub fn replace_range(&mut self, start: usize, end: usize, replacement: &str) {
        if self.buffer.get(start..end).is_none() {
            log::error!(
                "asked to replace bytes {start}..{end} of a {}-byte line, which are not a piece of it; the line is left as it was",
                self.buffer.len()
            );
            return;
        }
        self.record(EditKind::Other);
        self.leave_recall();
        self.buffer.replace_range(start..end, replacement);
        self.cursor = start + replacement.len();
    }

    /// Cursor position as a displayed column (character count before the cursor).
    /// Wide-character support (CJK) will land with text shaping (#20).
    #[must_use]
    pub fn cursor_col(&self) -> usize {
        self.before_cursor().chars().count()
    }

    /// The buffer in two: what is before the cursor, and what is
    /// after it.
    ///
    /// The cursor is always on a character boundary. Were it not (a
    /// bug in this file), that is written to the log as an error and
    /// the cursor is taken to be at the end of the buffer.
    fn at_cursor(&self) -> (&str, &str) {
        self.buffer.split_at_checked(self.cursor).unwrap_or_else(|| {
            log::error!(
                "the cursor is at byte {} of a {}-byte line, which is not the start of a character; the end of the line is used",
                self.cursor,
                self.buffer.len()
            );
            (self.buffer.as_str(), "")
        })
    }

    /// The text before the cursor. See [`Self::at_cursor`].
    fn before_cursor(&self) -> &str {
        self.at_cursor().0
    }

    /// Call before an edit at the cursor: a cursor that is not on a
    /// character boundary (see [`Self::at_cursor`]) goes to the end
    /// of the buffer, so the edit cannot cut a character in two.
    fn settle_cursor(&mut self) {
        self.cursor = self.before_cursor().len();
    }

    /// Insert text at the cursor position.
    pub fn insert_str(&mut self, text: &str) {
        let kind = match text.chars().next() {
            Some(c) if text.chars().count() == 1 && c.is_whitespace() => EditKind::TypeSpace,
            Some(_) if text.chars().count() == 1 => EditKind::TypeWord,
            _ => EditKind::Other, // paste, newline, multi-char
        };
        self.settle_cursor();
        self.record(kind);
        self.leave_recall();
        self.buffer.insert_str(self.cursor, text);
        self.cursor += text.len();
    }

    /// Delete the character before the cursor.
    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.settle_cursor();
        self.record(EditKind::Backspace);
        self.leave_recall();
        let prev = self.prev_char_boundary();
        self.buffer.replace_range(prev..self.cursor, "");
        self.cursor = prev;
    }

    /// Delete the character at the cursor.
    pub fn delete_forward(&mut self) {
        if self.cursor >= self.buffer.len() {
            return;
        }
        self.settle_cursor();
        self.record(EditKind::DeleteForward);
        self.leave_recall();
        let next = self.next_char_boundary();
        self.buffer.replace_range(self.cursor..next, "");
    }

    /// Move the cursor one character left. Ends the open undo group.
    pub fn move_left(&mut self) {
        self.break_group();
        self.cursor = self.prev_char_boundary();
    }

    /// Move the cursor one character right. Ends the open undo group.
    pub fn move_right(&mut self) {
        self.break_group();
        self.cursor = self.next_char_boundary();
    }

    /// Move the cursor to the start of the buffer.
    pub const fn home(&mut self) {
        self.break_group();
        self.cursor = 0;
    }

    /// Move the cursor to the end of the buffer.
    pub const fn end(&mut self) {
        self.break_group();
        self.cursor = self.buffer.len();
    }

    /// Clear the buffer without returning its contents. Used by Ctrl+C.
    /// Undoable — a stray Ctrl+C shouldn't cost you a long command.
    pub fn clear(&mut self) {
        // A search with nothing typed has an empty box and is still
        // something to abandon.
        self.leave_recall();
        if self.buffer.is_empty() {
            return;
        }
        self.record(EditKind::Other);
        self.buffer.clear();
        self.cursor = 0;
    }

    /// Extract the buffer and reset the editor. Appends the command to
    /// history. The returned string is the composed command — the caller
    /// forwards it to the PTY with a trailing `\r`.
    pub fn take_line(&mut self) -> String {
        let line = std::mem::take(&mut self.buffer);
        self.cursor = 0;
        self.history_cursor = None;
        self.saved_buffer = None;
        self.search = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_edit = EditKind::None;
        self.history.append(line.clone());
        line
    }

    /// The line is no longer the recalled command: it has been
    /// changed, and is now what is being typed. (A search sets the
    /// buffer itself and does not come through here.)
    fn leave_recall(&mut self) {
        self.history_cursor = None;
        self.saved_buffer = None;
        self.search = None;
    }

    fn prev_char_boundary(&self) -> usize {
        self.before_cursor()
            .char_indices()
            .last()
            .map_or(0, |(i, _)| i)
    }

    fn next_char_boundary(&self) -> usize {
        let (before, after) = self.at_cursor();
        after
            .char_indices()
            .nth(1)
            .map_or(self.buffer.len(), |(i, _)| before.len() + i)
    }
}

// --- History navigation ---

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

// --- Multi-line support (R5) ---
//
// The buffer holds embedded `\n` characters. `cursor` remains a byte
// offset. Existing single-line methods (`insert_str`, `backspace`, etc.)
// already handle newlines correctly because they don't special-case
// line boundaries. These new methods are the line-aware helpers F6
// will need when it wires up Shift+Enter / arrow-up / arrow-down
// handling. Nothing in R5 calls them — they're pure additive data-
// model scaffolding.
//
// Column math uses `.chars().count()`, which is right for Latin text
// and wrong for wide-character CJK (a CJK glyph is one `char` but
// two cells). Text shaping in #20 will fix that; for now all of
// multi-line editing treats columns as character counts.

impl InputEditor {
    /// Number of lines in the buffer. A buffer without any `\n` is
    /// one line; each `\n` adds another. Always at least 1.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.buffer.matches('\n').count() + 1
    }

    /// Zero-based line index containing the cursor.
    #[must_use]
    pub fn cursor_line(&self) -> usize {
        self.before_cursor().matches('\n').count()
    }

    /// Character-count column within the cursor's line, measured
    /// from the first character after the preceding `\n` (or the
    /// buffer start on line 0).
    #[must_use]
    pub fn cursor_col_in_line(&self) -> usize {
        self.current_line().chars().count()
    }

    /// Move the cursor to the first character of the current line.
    /// On a single-line buffer this is identical to `home()`.
    pub fn home_line(&mut self) {
        self.break_group();
        self.cursor = self.current_line_start();
    }

    /// Move the cursor to the last character of the current line —
    /// just before the trailing `\n`, or the buffer end on the
    /// final line.
    pub fn end_line(&mut self) {
        self.break_group();
        let (before, after) = self.at_cursor();
        let rel = after.find('\n').unwrap_or(after.len());
        self.cursor = before.len() + rel;
    }

    /// Insert a newline at the cursor position. Kept as its own
    /// method so F6 can bind Shift+Enter (or similar) to it
    /// explicitly rather than reaching into `insert_str("\n")`.
    pub fn insert_newline(&mut self) {
        self.insert_str("\n");
    }

    /// Move the cursor up one line, preserving the column where
    /// possible (clamped to the length of the target line).
    /// Returns `false` if already on line 0.
    pub fn move_up(&mut self) -> bool {
        self.break_group();
        // The previous line is what lies between the newline that
        // ends it (the one before the cursor's line) and the newline
        // before that (or the buffer start).
        let Some((above, current_line)) = self.before_cursor().rsplit_once('\n') else {
            return false; // already on the first line
        };
        let col = current_line.chars().count();
        let prev_line = above.rsplit_once('\n').map_or(above, |(_, line)| line);
        let prev_line_start = above.len() - prev_line.len();

        // Walk `col` chars into the previous line, or stop at its end.
        let target_offset = prev_line
            .char_indices()
            .nth(col)
            .map_or(prev_line.len(), |(i, _)| i);
        self.cursor = prev_line_start + target_offset;
        true
    }

    /// Move the cursor down one line, preserving the column where
    /// possible (clamped to the length of the target line).
    /// Returns `false` if already on the last line.
    pub fn move_down(&mut self) -> bool {
        self.break_group();
        let col = self.current_line().chars().count();

        // Next line starts right after the next '\n' from the cursor.
        let (before, after) = self.at_cursor();
        let Some((rest_of_line, below)) = after.split_once('\n') else {
            return false; // already on the last line
        };
        let next_line_start = before.len() + rest_of_line.len() + 1;

        // Next line ends at the following '\n' or the buffer end.
        let next_line = below.split_once('\n').map_or(below, |(line, _)| line);

        let target_offset = next_line
            .char_indices()
            .nth(col)
            .map_or(next_line.len(), |(i, _)| i);
        self.cursor = next_line_start + target_offset;
        true
    }

    /// The cursor's line, from its first character up to the cursor.
    fn current_line(&self) -> &str {
        let before = self.before_cursor();
        before.rsplit_once('\n').map_or(before, |(_, line)| line)
    }

    /// Byte offset of the first character on the cursor's current
    /// line.
    fn current_line_start(&self) -> usize {
        self.before_cursor().len() - self.current_line().len()
    }
}

#[cfg(test)]
mod tests {
    fn with_commands(commands: &[&str]) -> InputEditor {
        let history = CommandHistory::in_memory(100);
        for command in commands {
            history.append(command.to_string());
        }
        InputEditor::with_history(history)
    }

    #[test]
    fn searching_the_history_narrows_as_you_type() {
        let mut editor = with_commands(&[
            "git pull",
            "cargo build",
            "git push origin main",
            "ls",
            "git pull",
            "Cargo test",
        ]);
        editor.insert_str("draft");
        a_search_that_matches_nothing_keeps_the_words(&mut editor);
        typing_narrows_and_stepping_stops_at_the_oldest(&mut editor);
        words_match_in_any_order_and_any_case(&mut editor);
        esc_puts_the_draft_back(&mut editor);
        a_kept_command_is_in_the_buffer(&mut editor);
    }

    fn a_search_that_matches_nothing_keeps_the_words(editor: &mut InputEditor) {
        editor.search_start();
        assert_eq!(editor.search_query(), Some("draft"));
        assert!(editor.search_matches().is_empty());
        assert_eq!(editor.buffer(), "draft", "nothing matches: the words stay");
        for _ in 0..5 {
            editor.search_backspace();
        }
        // Everything, each command once, newest last.
        assert_eq!(editor.search_matches(), [1, 2, 3, 4, 5]);
        assert_eq!(editor.buffer(), "Cargo test", "the newest");
    }

    fn typing_narrows_and_stepping_stops_at_the_oldest(editor: &mut InputEditor) {
        editor.search_type("git");
        assert_eq!(editor.search_matches(), [2, 4]);
        assert_eq!(editor.buffer(), "git pull");
        editor.search_step(-1);
        assert_eq!(editor.buffer(), "git push origin main");
        editor.search_step(-1);
        assert_eq!(
            editor.buffer(),
            "git push origin main",
            "stops at the oldest"
        );
        editor.search_step(1);
        editor.search_step(1);
        assert_eq!(editor.buffer(), "git pull");
    }

    fn words_match_in_any_order_and_any_case(editor: &mut InputEditor) {
        editor.search_type(" MAIN");
        assert_eq!(editor.search_query(), Some("git MAIN"));
        assert_eq!(editor.search_matches(), [2]);
        editor.search_type(" pu");
        assert_eq!(editor.buffer(), "git push origin main");
        for _ in 0..12 {
            editor.search_backspace();
        }
        editor.search_type("carg");
        assert_eq!(editor.search_matches(), [1, 5], "any case");
    }

    fn esc_puts_the_draft_back(editor: &mut InputEditor) {
        editor.cancel_history_recall();
        assert_eq!(editor.buffer(), "draft");
        assert_eq!(editor.search_query(), None);
    }

    /// Kept: the command is in the buffer to edit or run.
    fn a_kept_command_is_in_the_buffer(editor: &mut InputEditor) {
        editor.search_start();
        for _ in 0..5 {
            editor.search_backspace();
        }
        editor.search_type("build");
        assert!(editor.search_keep());
        assert!(!editor.search_keep(), "no search to keep from");
        assert_eq!(editor.buffer(), "cargo build");
        assert_eq!(editor.search_query(), None);
        assert_eq!(editor.take_line(), "cargo build");
    }

    /// A search begun while walking back keeps the draft that walk
    /// saved, and starts with nothing typed.
    #[test]
    fn a_search_from_a_recall_keeps_the_draft() {
        let mut editor = with_commands(&["git pull", "ls"]);
        editor.insert_str("draft");
        editor.history_prev();
        assert_eq!(editor.buffer(), "ls");
        editor.search_start();
        assert_eq!(editor.search_query(), Some(""), "not the recalled line");
        editor.search_type("git");
        assert_eq!(editor.buffer(), "git pull");
        editor.cancel_history_recall();
        assert_eq!(editor.buffer(), "draft");
        assert!(!editor.is_in_history_recall());
    }

    /// Leaving a search that matched nothing puts back what was
    /// being typed, not the words searched for.
    #[test]
    fn a_search_that_found_nothing_leaves_the_draft() {
        let mut editor = with_commands(&["git pull", "ls"]);
        editor.insert_str("dra");
        editor.search_start();
        editor.search_type("zzz");
        assert_eq!(editor.buffer(), "drazzz");
        assert!(!editor.search_keep(), "no command was kept");
        assert_eq!(editor.buffer(), "dra");
        assert_eq!(editor.search_query(), None);
        assert!(!editor.is_in_history_recall());
    }

    /// Text put into the box during a search (a paste from the
    /// palette or the menu bar, which do not go through the keys)
    /// ends the search with the command and the text both there.
    #[test]
    fn an_edit_during_a_search_ends_it_and_keeps_the_line() {
        let mut editor = with_commands(&["git pull", "ls"]);
        editor.insert_str("draft");
        editor.search_start();
        for _ in 0..5 {
            editor.search_backspace();
        }
        editor.search_type("git");
        assert_eq!(editor.buffer(), "git pull");
        editor.insert_str(" --rebase");
        assert_eq!(editor.search_query(), None);
        assert_eq!(editor.buffer(), "git pull --rebase");
        assert!(!editor.search_keep());
        assert_eq!(editor.buffer(), "git pull --rebase", "not wiped");
        assert_eq!(editor.take_line(), "git pull --rebase");
    }

    /// A pane walking back is not moved when the oldest commands are
    /// dropped under it: a place is a command's for good.
    #[test]
    fn a_walk_is_not_moved_when_old_commands_are_dropped() {
        let history = CommandHistory::in_memory(3);
        for command in ["a", "b", "c"] {
            history.append(command.into());
        }
        let mut editor = InputEditor::with_history(history.clone());
        editor.history_prev();
        editor.history_prev();
        assert_eq!(editor.buffer(), "b");
        // Another pane runs two commands: `a` and `b` are dropped.
        history.append("d".into());
        history.append("e".into());
        editor.history_next();
        assert_eq!(editor.buffer(), "c", "the oldest kept: one press");
        editor.history_prev();
        assert_eq!(editor.buffer(), "c", "b is gone: c is the oldest");
        editor.history_next();
        editor.history_next();
        assert_eq!(editor.buffer(), "e");

        let mut editor = InputEditor::with_history(history.clone());
        editor.search_start();
        assert_eq!(editor.search_matches(), [2, 3, 4]);
        history.append("f".into());
        editor.search_step(-1);
        assert_eq!(editor.buffer(), "d", "the match before e");
        // `c` has been dropped: `d` is the oldest to stand on.
        editor.search_step(-1);
        assert_eq!(editor.buffer(), "d");
    }

    #[test]
    fn a_command_taken_from_the_history_is_the_line_being_typed() {
        let mut editor = with_commands(&["git pull", "cargo build", "ls"]);
        editor.insert_str("draft");
        editor.search_start();
        assert!(editor.take_from_history(1));
        assert_eq!(editor.buffer(), "cargo build");
        assert_eq!(editor.cursor(), 11);
        assert_eq!(editor.search_query(), None);
        assert!(!editor.is_in_history_recall());
        assert!(!editor.take_from_history(99));
        assert_eq!(editor.buffer(), "cargo build");
        // It can be undone, back to what was being typed.
        editor.undo();
        editor.undo();
        assert_eq!(editor.buffer(), "draft");
    }

    /// Ctrl+C ends a recall or a search for good: nothing of it is
    /// left for Esc or the arrows to bring back.
    #[test]
    fn clearing_the_line_ends_a_recall_and_a_search() {
        let mut editor = with_commands(&["git pull", "ls"]);
        editor.insert_str("draft");
        editor.history_prev();
        editor.clear();
        assert_eq!(editor.buffer(), "");
        assert!(!editor.is_in_history_recall());
        editor.cancel_history_recall();
        assert_eq!(editor.buffer(), "", "the old draft is gone");

        // A search with nothing typed and nothing in the box.
        let mut editor = InputEditor::new();
        editor.search_start();
        assert_eq!(editor.search_query(), Some(""));
        editor.clear();
        assert_eq!(editor.search_query(), None);

        let mut editor = with_commands(&["git pull", "ls"]);
        editor.search_start();
        assert_eq!(editor.buffer(), "ls");
        editor.clear();
        assert_eq!(editor.buffer(), "");
        assert_eq!(editor.search_query(), None);
        assert!(!editor.is_in_history_recall());
    }

    /// A recalled command that is then changed is a new command
    /// being typed: the walk is over, and Up starts from the newest.
    #[test]
    fn changing_a_recalled_command_ends_the_recall() {
        let edits: [fn(&mut InputEditor); 5] = [
            |e| e.insert_str("x"),
            |e| e.backspace(),
            |e| {
                e.home();
                e.delete_forward();
            },
            |e| e.replace_range(0, 1, "z"),
            |e| {
                e.undo();
            },
        ];
        for edit in edits {
            let mut editor = with_commands(&["git pull", "cargo build", "ls"]);
            editor.history_prev();
            editor.history_prev();
            assert_eq!(editor.history_cursor(), Some(1));
            edit(&mut editor);
            assert_eq!(editor.history_cursor(), None);
            editor.history_prev();
            assert_eq!(editor.buffer(), "ls");
        }
        // Moving the cursor changes nothing.
        let mut editor = with_commands(&["git pull", "ls"]);
        editor.history_prev();
        editor.move_left();
        editor.home();
        assert!(editor.is_in_history_recall());
    }

    use super::*;

    #[test]
    fn line_count_single_line() {
        let e = InputEditor::new();
        assert_eq!(e.line_count(), 1);
    }

    #[test]
    fn line_count_three_lines() {
        let mut e = InputEditor::new();
        e.insert_str("a\nb\nc");
        assert_eq!(e.line_count(), 3);
    }

    #[test]
    fn cursor_line_tracks_newlines() {
        let mut e = InputEditor::new();
        e.insert_str("foo\nbar\nbaz");
        // Cursor at end of buffer, which is line 2
        assert_eq!(e.cursor_line(), 2);
        e.home();
        assert_eq!(e.cursor_line(), 0);
    }

    #[test]
    fn move_up_preserves_column() {
        let mut e = InputEditor::new();
        e.insert_str("hello\nworld");
        // Cursor at end of "world" — col 5, line 1
        assert_eq!(e.cursor_line(), 1);
        assert_eq!(e.cursor_col_in_line(), 5);
        assert!(e.move_up());
        assert_eq!(e.cursor_line(), 0);
        assert_eq!(e.cursor_col_in_line(), 5);
    }

    #[test]
    fn move_up_clamps_to_shorter_line() {
        let mut e = InputEditor::new();
        e.insert_str("hi\nworld");
        // Cursor at end of "world" — col 5, line 1
        assert!(e.move_up());
        // "hi" is only 2 chars, so cursor clamps to end of "hi"
        assert_eq!(e.cursor_line(), 0);
        assert_eq!(e.cursor_col_in_line(), 2);
    }

    #[test]
    fn move_up_returns_false_on_first_line() {
        let mut e = InputEditor::new();
        e.insert_str("hello");
        assert!(!e.move_up());
    }

    #[test]
    fn move_down_preserves_column_and_reports_false_at_end() {
        let mut e = InputEditor::new();
        e.insert_str("foo\nbar\nbaz");
        e.home(); // back to (0, 0)
        assert!(e.move_down());
        assert_eq!(e.cursor_line(), 1);
        assert_eq!(e.cursor_col_in_line(), 0);
        assert!(e.move_down());
        assert_eq!(e.cursor_line(), 2);
        // Last line — can't go further
        assert!(!e.move_down());
    }

    #[test]
    fn home_line_and_end_line_in_middle_of_multi_line() {
        let mut e = InputEditor::new();
        e.insert_str("first\nsecond\nthird");
        // Cursor at end of "third" (col 5). Move up preserves column,
        // so we land at col 5 inside "second" (which is 6 chars long
        // and easily accommodates col 5).
        e.move_up();
        assert_eq!(e.cursor_line(), 1);
        assert_eq!(e.cursor_col_in_line(), 5);
        // home_line jumps to the start of "second"
        e.home_line();
        assert_eq!(e.cursor_col_in_line(), 0);
        // end_line jumps to the end of "second" (col 6)
        e.end_line();
        assert_eq!(e.cursor_col_in_line(), 6);
    }

    #[test]
    fn insert_newline_splits_buffer() {
        let mut e = InputEditor::new();
        e.insert_str("hello");
        e.insert_newline();
        e.insert_str("world");
        assert_eq!(e.line_count(), 2);
        assert_eq!(e.buffer(), "hello\nworld");
    }

    // ---- undo / redo (F17) ----

    fn type_str(e: &mut InputEditor, text: &str) {
        for ch in text.chars() {
            e.insert_str(&ch.to_string());
        }
    }

    #[test]
    fn typing_coalesces_by_word_and_undo_redo_round_trips() {
        let mut e = InputEditor::new();
        type_str(&mut e, "git commit");
        assert_eq!(e.buffer(), "git commit");
        assert!(e.undo());
        assert_eq!(e.buffer(), "git ", "one word (and its space) per step");
        assert_eq!(e.cursor(), 4);
        assert!(e.undo());
        assert_eq!(e.buffer(), "");
        assert!(!e.undo(), "nothing left");
        assert!(e.redo());
        assert_eq!(e.buffer(), "git ");
        assert!(e.redo());
        assert_eq!(e.buffer(), "git commit");
        assert!(!e.redo());
    }

    #[test]
    fn backspaces_coalesce_and_new_edit_clears_redo() {
        let mut e = InputEditor::new();
        type_str(&mut e, "hello");
        e.backspace();
        e.backspace();
        assert_eq!(e.buffer(), "hel");
        assert!(e.undo());
        assert_eq!(e.buffer(), "hello", "both backspaces undone together");
        assert!(e.undo());
        assert_eq!(e.buffer(), "");
        assert!(e.redo());
        assert_eq!(e.buffer(), "hello");
        type_str(&mut e, "!");
        assert!(!e.redo(), "a fresh edit clears the redo stack");
        assert_eq!(e.buffer(), "hello!");
    }

    #[test]
    fn movement_splits_groups_and_paste_clear_are_own_steps() {
        let mut e = InputEditor::new();
        type_str(&mut e, "ab");
        e.move_left();
        type_str(&mut e, "X");
        assert_eq!(e.buffer(), "aXb");
        assert!(e.undo());
        assert_eq!(e.buffer(), "ab", "typing after a move is its own group");
        e.end();
        e.insert_str(" && make"); // paste: multi-char
        assert_eq!(e.buffer(), "ab && make");
        e.clear();
        assert_eq!(e.buffer(), "");
        assert!(e.undo());
        assert_eq!(e.buffer(), "ab && make", "clear is undoable");
        assert!(e.undo());
        assert_eq!(e.buffer(), "ab", "paste is one step");
    }

    #[test]
    fn take_line_resets_undo_history() {
        let mut e = InputEditor::new();
        type_str(&mut e, "ls");
        drop(e.take_line());
        assert!(!e.undo());
        assert_eq!(e.buffer(), "");
    }

    /// A range that cuts a character in two, runs past the end or
    /// runs backwards changes nothing (it used to panic).
    #[test]
    fn replacing_what_is_not_a_piece_of_the_line_changes_nothing() {
        let mut e = InputEditor::new();
        e.insert_str("caf\u{e9} x");
        for (start, end) in [(4, 5), (0, 4), (2, 99), (5, 2)] {
            e.replace_range(start, end, "!");
            assert_eq!(e.buffer(), "caf\u{e9} x", "{start}..{end}");
            assert_eq!(e.cursor(), 7);
        }
        e.replace_range(3, 5, "e");
        assert_eq!(e.buffer(), "cafe x");
        assert_eq!(e.cursor(), 4);
    }

    /// A cursor inside a character cannot come about; were it to,
    /// every reading and edit treats it as the end of the line.
    #[test]
    fn a_cursor_inside_a_character_is_taken_as_the_end() {
        let mut e = InputEditor::new();
        e.insert_str("a\nh\u{e9}");
        e.cursor = 4; // inside the two-byte `é`
        assert_eq!(e.cursor_col(), 4);
        assert_eq!(e.cursor_line(), 1);
        assert_eq!(e.cursor_col_in_line(), 2);
        e.insert_str("!");
        assert_eq!(e.buffer(), "a\nh\u{e9}!");
        e.cursor = 4;
        e.backspace();
        assert_eq!(e.buffer(), "a\nh\u{e9}");
        e.cursor = 4;
        e.move_left();
        assert_eq!(e.cursor(), 3);
        e.cursor = 4;
        assert!(e.move_up());
        assert_eq!(e.cursor(), 1);
        e.cursor = 4;
        e.end_line();
        assert_eq!(e.cursor(), 5);
    }
}
