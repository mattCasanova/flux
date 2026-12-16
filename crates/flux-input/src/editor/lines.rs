//! Multi-line support (R5).
//!
//! The buffer holds embedded `\n` characters. `cursor` remains a byte
//! offset. Existing single-line methods (`insert_str`, `backspace`, etc.)
//! already handle newlines correctly because they don't special-case
//! line boundaries. These new methods are the line-aware helpers F6
//! will need when it wires up Shift+Enter / arrow-up / arrow-down
//! handling. Nothing in R5 calls them — they're pure additive data-
//! model scaffolding.
//!
//! Column math uses `.chars().count()`, which is right for Latin text
//! and wrong for wide-character CJK (a CJK glyph is one `char` but
//! two cells). Text shaping in #20 will fix that; for now all of
//! multi-line editing treats columns as character counts.

use super::InputEditor;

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
