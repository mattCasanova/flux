//! Input editor — a text buffer with cursor, history, and fine-grained
//! edit operations driven by the app.
//!
//! On Enter, the app calls [`InputEditor::take_line`] to extract the
//! composed command, append it to history, and forward it to the PTY.

mod lines;
mod recall;
mod suggest;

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
        let was = self.put_back(snapshot);
        self.redo_stack.push(was);
        true
    }

    /// Redo the last undone group. Returns false when there is nothing
    /// to redo.
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo_stack.pop() else {
            return false;
        };
        let was = self.put_back(snapshot);
        self.undo_stack.push(was);
        true
    }

    /// Make the line what `snapshot` holds, and return what it was:
    /// the step both undo and redo take.
    fn put_back(&mut self, snapshot: Snapshot) -> Snapshot {
        let was = Snapshot {
            buffer: std::mem::replace(&mut self.buffer, snapshot.buffer),
            cursor: std::mem::replace(&mut self.cursor, snapshot.cursor),
        };
        self.last_edit = EditKind::None;
        self.leave_recall();
        was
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
        self.insert_as(kind, text);
    }

    /// Insert `text` at the cursor as an edit of `kind`: how it joins
    /// the undo step before it.
    fn insert_as(&mut self, kind: EditKind, text: &str) {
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

#[cfg(test)]
mod tests;
