//! Find in scrollback: the query, stepping between matches, and
//! flagging matched cells in a snapshot.

use super::{
    Boundary, CellFlags, Column, Dimensions, Direction, Line, Match, Point, RegexSearch, Scroll,
    Side, TerminalGrid, TerminalState, num,
};

/// Search state — the compiled query and the focused match (grid
/// coordinates; alacritty keeps them meaningful across scrolling only
/// while the content exists, so `focused` is re-resolved on demand).
pub(super) struct SearchState {
    regex: RegexSearch,
    focused: Option<Match>,
}

/// Escape regex metacharacters so a query is matched literally.
pub(super) fn regex_escape(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 8);
    for ch in query.chars() {
        if matches!(
            ch,
            '\\' | '.'
                | '+'
                | '*'
                | '?'
                | '('
                | ')'
                | '|'
                | '['
                | ']'
                | '{'
                | '}'
                | '^'
                | '$'
                | '#'
                | '&'
                | '-'
                | '~'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

impl TerminalState {
    /// Start or update a search. `query` is matched literally,
    /// case-insensitively. Returns false when the query is empty or
    /// cannot compile. The first match at or above the viewport's
    /// bottom is focused and scrolled into view.
    pub fn search_set(&mut self, query: &str) -> bool {
        if query.is_empty() {
            self.search = None;
            return false;
        }
        let pattern = format!("(?i){}", regex_escape(query));
        match RegexSearch::new(&pattern) {
            Ok(regex) => {
                self.search = Some(SearchState {
                    regex,
                    focused: None,
                });
                // Search backwards from the bottom of the live screen so
                // the newest match is focused first (like a pager's `?`).
                let origin = Point::new(
                    Line(num::i32_from_usize(self.rows) - 1),
                    Column(self.cols.saturating_sub(1)),
                );
                self.search_step_from(origin, Direction::Left);
                true
            }
            Err(e) => {
                log::warn!("search regex failed to compile: {e}");
                self.search = None;
                false
            }
        }
    }

    /// End the search: its matches are no longer marked.
    pub fn search_clear(&mut self) {
        self.search = None;
    }

    /// Whether a search is on.
    #[must_use]
    pub const fn search_active(&self) -> bool {
        self.search.is_some()
    }

    /// Focus the next match below the current one (wraps).
    pub fn search_next(&mut self) {
        let Some(focused) = self.search.as_ref().and_then(|s| s.focused.clone()) else {
            let origin = Point::new(
                Line(-(num::i32_from_usize(self.term.grid().history_size()))),
                Column(0),
            );
            self.search_step_from(origin, Direction::Right);
            return;
        };
        let origin = focused.end().add(&self.term, Boundary::Grid, 1);
        self.search_step_from(origin, Direction::Right);
    }

    /// Focus the previous match above the current one (wraps).
    pub fn search_prev(&mut self) {
        let Some(focused) = self.search.as_ref().and_then(|s| s.focused.clone()) else {
            let origin = Point::new(
                Line(num::i32_from_usize(self.rows) - 1),
                Column(self.cols.saturating_sub(1)),
            );
            self.search_step_from(origin, Direction::Left);
            return;
        };
        let origin = focused.start().sub(&self.term, Boundary::Grid, 1);
        self.search_step_from(origin, Direction::Left);
    }

    pub(super) fn search_step_from(&mut self, origin: Point, direction: Direction) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let side = match direction {
            Direction::Right => Side::Left,
            Direction::Left => Side::Right,
        };
        let found = self
            .term
            .search_next(&mut search.regex, origin, direction, side, None);
        search.focused.clone_from(&found);
        if let Some(m) = found {
            self.scroll_line_into_view(m.start().line.0);
        }
    }

    /// Scroll so grid `line` sits inside the viewport (centered when it
    /// was outside). No-op if already visible.
    pub(super) fn scroll_line_into_view(&mut self, line: i32) {
        let offset = num::i32_from_usize(self.display_offset());
        let rows = num::i32_from_usize(self.rows);
        let top = -offset;
        if line >= top && line < top + rows {
            return;
        }
        let want_offset = (rows / 2 - line).max(0);
        self.term
            .scroll_display(Scroll::Delta(want_offset - offset));
    }

    /// `(position_of_focused, total)` match counts over the whole
    /// buffer, for the search bar's `n/N`. Walks the buffer once per
    /// call — fine for a UI refresh, and the walk stops the moment the
    /// wrap-around comes back to an earlier match.
    #[must_use]
    pub fn search_status(&self) -> Option<(Option<usize>, usize)> {
        let search = self.search.as_ref()?;
        let mut regex = search.regex.clone();
        let mut count = 0usize;
        let mut position: Option<usize> = None;
        let mut origin = Point::new(
            Line(-(num::i32_from_usize(self.term.grid().history_size()))),
            Column(0),
        );
        let bottom = Point::new(
            Line(num::i32_from_usize(self.rows) - 1),
            Column(self.cols.saturating_sub(1)),
        );
        while let Some(m) = self.term.regex_search_right(&mut regex, origin, bottom) {
            if *m.start() < origin {
                break; // wrapped
            }
            count += 1;
            if search.focused.as_ref() == Some(&m) {
                position = Some(count);
            }
            if *m.end() >= bottom {
                break;
            }
            origin = m.end().add(&self.term, Boundary::Grid, 1);
        }
        Some((position, count))
    }

    /// Set `SEARCH_MATCH` on every visible match cell and `SEARCH_FOCUS` on
    /// the focused one. Walks only the viewport's rows.
    pub(super) fn flag_search_matches(&self, grid: &mut TerminalGrid, offset: usize) {
        let Some(search) = self.search.as_ref() else {
            return;
        };
        let mut regex = search.regex.clone();
        let top = Point::new(Line(-(num::i32_from_usize(offset))), Column(0));
        let bottom = Point::new(
            Line(num::i32_from_usize(self.rows) - 1 - num::i32_from_usize(offset)),
            Column(self.cols.saturating_sub(1)),
        );
        let mut origin = top;
        while let Some(m) = self.term.regex_search_right(&mut regex, origin, bottom) {
            // The search was asked for `origin..=bottom` and can
            // come back with a match from outside it. When `origin`
            // is the cell a wide character left empty at the end of
            // the last row, the terminal library starts on the row
            // below and goes on round the scrollback: it gives a
            // match under the view, or one from above (which, taken
            // again, would be found again without end).
            if *m.start() < origin || *m.start() > bottom {
                break;
            }
            // The match starts in view. It can end under it: a wide
            // character that did not fit the last row is found from
            // the cell it left empty there, and lies on the row
            // below. A cell under the view is passed over.
            let focused = search.focused.as_ref() == Some(&m);
            let mut point = *m.start();
            loop {
                let row = point.line.0 + num::i32_from_usize(offset);
                if (0..num::i32_from_usize(self.rows)).contains(&row) {
                    let row = num::usize_from_i32(row);
                    let mut cell = *grid.get(row, point.column.0);
                    cell.flags |= CellFlags::SEARCH_MATCH;
                    if focused {
                        cell.flags |= CellFlags::SEARCH_FOCUS;
                    }
                    grid.set(row, point.column.0, cell);
                }
                if point >= *m.end() {
                    break;
                }
                point = point.add(&self.term, Boundary::Grid, 1);
            }
            if *m.end() >= bottom {
                break;
            }
            origin = m.end().add(&self.term, Boundary::Grid, 1);
        }
    }
}
