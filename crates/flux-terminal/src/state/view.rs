//! What a pane shows: the grid snapshot handed to the renderer —
//! which rows are in view, the hidden live prompt, block header
//! decoration, the sticky header, and color resolution.

use super::{
    Cell, CellData, CellFlags, Dimensions, Point, Scroll, TerminalGrid, TerminalState, num, vte,
};

mod colors;
mod decorate;
mod dots;
mod heading;
mod links;
mod sticky;
mod wide;

pub(super) use decorate::format_duration;
pub use dots::Dots;
use links::{links_in, underline_links};
use wide::share_marks_of_wide_pairs;

/// What the snapshot should do to the viewport: which live-prompt rows
/// (grid coordinates, inclusive) to hide, and how far to bump the
/// display offset to fill blank rows at the top with recent history.
#[derive(Debug, Clone, Copy)]
pub(super) struct ViewPlan {
    hidden: Option<(i64, i64)>,
    bump: usize,
}

/// Alacritty's flags for a cell, as the renderer's.
#[inline]
fn cell_flags(from: alacritty_terminal::term::cell::Flags, selected: bool) -> CellFlags {
    use alacritty_terminal::term::cell::Flags;
    let mut flags = CellFlags::empty();
    if selected {
        flags |= CellFlags::SELECTION;
    }
    if from.contains(Flags::BOLD) {
        flags |= CellFlags::BOLD;
    }
    if from.contains(Flags::ITALIC) {
        flags |= CellFlags::ITALIC;
    }
    // Any kind of underline: plain, double, curly, dotted, dashed.
    // Flux draws one plain line for each of them.
    if from.intersects(Flags::ALL_UNDERLINES) {
        flags |= CellFlags::UNDERLINE;
    }
    if from.contains(Flags::STRIKEOUT) {
        flags |= CellFlags::STRIKE;
    }
    if from.contains(Flags::HIDDEN) {
        flags |= CellFlags::HIDDEN;
    }
    // `Flags::DIM` alone: `DIM_BOLD` is both bits, so asking for it
    // finds dim text only when it is bold too.
    if from.contains(Flags::DIM) {
        flags |= CellFlags::DIM;
    }
    if from.contains(Flags::WIDE_CHAR) {
        flags |= CellFlags::WIDE_CHAR;
    }
    if from.contains(Flags::WIDE_CHAR_SPACER) {
        flags |= CellFlags::WIDE_SPACER;
    }
    flags
}

/// What the viewport's rows hold, kept as its cells go by, for
/// finding links once they are all in: each row's characters with the
/// column each stands in, whether the row runs on into the next, and
/// the cells a program marked as a link itself (OSC 8), with its
/// target.
struct RowsRead {
    text: Vec<Vec<(char, usize)>>,
    runs_on: Vec<bool>,
    marked: Vec<((usize, usize), String)>,
}

impl RowsRead {
    fn new(rows: usize) -> Self {
        Self {
            text: vec![Vec::new(); rows],
            runs_on: vec![false; rows],
            marked: Vec::new(),
        }
    }

    /// Take note of the cell at `row`, `col` (a place in view).
    #[inline]
    fn note(&mut self, row: usize, col: usize, cell: &Cell) {
        use alacritty_terminal::term::cell::Flags;
        // The second cell of a wide character holds nothing: left
        // out, so a URL with one in it is not cut there.
        // Both lists have a place for every row on screen, and `row`
        // is one.
        if !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
            && let Some(chars) = self.text.get_mut(row)
        {
            chars.push((cell.c, col));
        }
        if let Some(runs_on) = self.runs_on.get_mut(row) {
            *runs_on |= cell.flags.contains(Flags::WRAPLINE);
        }
        if let Some(link) = cell.hyperlink() {
            self.marked.push(((row, col), link.uri().to_string()));
        }
    }
}

impl TerminalState {
    /// Snapshot the current terminal grid for rendering.
    ///
    /// With the semantic stream on and the shell waiting at a prompt,
    /// the live prompt rows are pulled off the bottom of the viewport
    /// (see `HiddenPrompt`) and `grid.cursor` reports the row above them
    /// as the bottom-anchor row. Completed spans get their header rows
    /// tinted, the command echo bold, and failed commands a red tint plus
    /// `✘ code` at the right edge. `grid.display_offset` stays the
    /// user's own scroll offset — the hidden-prompt bump is invisible to
    /// scroll logic and only folded into mouse mapping via
    /// `viewport_to_point`.
    pub fn grid_snapshot(&mut self) -> TerminalGrid {
        let user_offset = self.display_offset();
        let plan = self.plan_view();
        self.view_bump = 0;
        if plan.bump > 0 {
            self.term
                .scroll_display(Scroll::Delta(num::i32_from_usize(plan.bump)));
            self.view_bump = self.display_offset() - user_offset;
        }

        let mut grid = self.snapshot_viewport();
        grid.display_offset = user_offset;

        if let Some(id) = self.selected_block
            && !self.tracker.spans().any(|s| s.prompt_start == id)
        {
            self.selected_block = None; // block pruned or cleared away
        }
        if self.blocks_enabled && !self.is_alt_screen() {
            let offset = user_offset + self.view_bump;
            self.decorate_spans(&mut grid, offset);
            if let Some(hidden) = plan.hidden {
                self.blank_hidden_prompt(&mut grid, hidden, offset, user_offset == 0);
            }
        }
        self.dots = self.paint_dots(&mut grid, user_offset + self.view_bump);
        self.flag_search_matches(&mut grid, user_offset + self.view_bump);
        if self.blocks_enabled && !self.is_alt_screen() {
            self.pin_sticky_header(&mut grid, user_offset + self.view_bump);
            self.dots = self.dots.or_else(|| self.dots_on_bar(&mut grid));
        }
        share_marks_of_wide_pairs(&mut grid);

        if self.view_bump > 0 {
            self.term
                .scroll_display(Scroll::Delta(-num::i32_from_usize(self.view_bump)));
        }
        // A link whose cells were since blanked (the hidden prompt's
        // rows) is no longer on show.
        let cols = self.cols;
        let cells = &grid.cells;
        grid.links.retain(|link| {
            link.cells.iter().all(|&(row, col)| {
                cells
                    .get(row * cols + col)
                    .is_some_and(|cell| cell.flags.contains(CellFlags::UNDERLINE))
            })
        });
        grid
    }

    /// Plain viewport → `TerminalGrid` conversion at alacritty's current
    /// display offset.
    pub(super) fn snapshot_viewport(&self) -> TerminalGrid {
        let content = self.term.renderable_content();
        let mut grid = TerminalGrid::new(self.cols, self.rows);
        // Alacritty's display_iter yields points in GRID coordinates,
        // where scrolled-into-history rows have NEGATIVE line numbers
        // (line 0 is the top of the live screen, -1 the line above it).
        // Viewport row = grid line + display_offset. Getting this wrong
        // renders a scrolled view as blank — regression-tested below.
        let display_offset = num::i32_from_usize(content.display_offset);
        grid.display_offset = content.display_offset;
        grid.history_size = self.term.grid().history_size();

        // Scrolled up, the cursor converts to a row at/below the
        // viewport bottom and is not in view.
        if let Some(cursor) = self.place_in_view(content.cursor.point, display_offset) {
            grid.cursor = Some(cursor);
        }
        grid.cursor_hidden = matches!(content.cursor.shape, vte::ansi::CursorShape::Hidden);

        // Selection range in grid coordinates — alacritty resolves the
        // content-anchored selection against the current viewport.
        let selection_range = content.selection;

        let mut read = RowsRead::new(self.rows);
        for cell in content.display_iter {
            let Some((col, row)) = self.place_in_view(cell.point, display_offset) else {
                continue;
            };
            let selected = selection_range.is_some_and(|range| range.contains(cell.point));
            read.note(row, col, cell.cell);
            self.show_cell(&mut grid, (row, col), cell.cell, selected);
        }

        grid.links = links_in(&read.text, &read.runs_on, read.marked);
        underline_links(&mut grid);
        grid
    }

    /// Show the terminal's `cell` at `at` (row, column) of `grid`, as
    /// the screen has it: its character and the code points of no
    /// width after it (an accent, a variation selector), its colors,
    /// its marks, and whether it is `selected`.
    pub(super) fn show_cell(
        &self,
        grid: &mut TerminalGrid,
        (row, col): (usize, usize),
        cell: &Cell,
        selected: bool,
    ) {
        let (fg, bg) = self.cell_colors(cell);
        grid.set(
            row,
            col,
            CellData {
                character: cell.c,
                fg,
                bg,
                flags: cell_flags(cell.flags, selected),
            },
        );
        if let Some(more) = cell.zerowidth() {
            grid.join(row, col, more);
        }
    }

    /// Where a point of the grid shows in the viewport, as (column,
    /// row); `None` if it is not in view.
    #[inline]
    fn place_in_view(&self, point: Point, display_offset: i32) -> Option<(usize, usize)> {
        let col = point.column.0;
        let row = point.line.0 + display_offset;
        if row < 0 {
            return None;
        }
        let row = num::usize_from_i32(row);
        (col < self.cols && row < self.rows).then_some((col, row))
    }

    /// Decide what the snapshot shows. With the semantic stream on:
    /// the live prompt's rows are hidden, and blank rows that would sit
    /// above the content (the renderer bottom-anchors on the last
    /// content row) are filled with recent history — never older than
    /// `view_floor`, so a cleared screen stays cleared and a full
    /// screen stays continuous.
    pub(super) fn plan_view(&self) -> ViewPlan {
        let none = ViewPlan {
            hidden: None,
            bump: 0,
        };
        if !self.blocks_enabled || self.is_alt_screen() {
            return none;
        }
        let history = self.term.grid().history_size();
        let rows = num::i64_from_usize(self.rows);
        let hidden = self.hidden_prompt().map(|(start, end)| {
            (
                self.tracker.line(history, start),
                self.tracker.line(history, end),
            )
        });
        // Last row holding content once the prompt is hidden — the row
        // the renderer will anchor at the bottom.
        let last_content_line = match hidden {
            Some((start_line, _)) if (0..rows).contains(&start_line) => start_line - 1,
            _ => i64::from(self.term.grid().cursor.point.line.0),
        };
        let blank_top = (rows - 1 - last_content_line).clamp(0, rows);
        let screen_top = self.tracker.abs(history, 0);
        let max_pull = (screen_top - self.view_floor).clamp(0, num::i64_from_usize(history));
        ViewPlan {
            hidden,
            bump: num::usize_from_i64(blank_top.min(max_pull)),
        }
    }

    /// Blank the live prompt rows still inside the viewport and move the
    /// bottom-anchor row to the last row above them.
    pub(super) fn blank_hidden_prompt(
        &self,
        grid: &mut TerminalGrid,
        hidden: (i64, i64),
        offset: usize,
        at_tail: bool,
    ) {
        let blank = CellData {
            character: ' ',
            fg: self.theme.foreground,
            bg: self.theme.background,
            flags: CellFlags::empty(),
        };
        let (start_line, end_line) = hidden;
        let first_row = start_line + num::i64_from_usize(offset);
        let last_row = end_line + num::i64_from_usize(offset);
        for row in first_row.max(0)..=last_row.min(num::i64_from_usize(self.rows) - 1) {
            for col in 0..self.cols {
                grid.set(num::usize_from_i64(row), col, blank);
            }
        }
        // Anchor: bottom-hugging content against the input bar is a
        // TAIL-ONLY presentation. The moment the user scrolls, the view
        // must be a plain window over the buffer — old content enters
        // at the top edge and slides down per notch, like every
        // terminal. Keeping the anchor while scrolled pinned content to
        // the bottom edge instead, which read as "a cover being lifted"
        // (dogfood, 2026-08-15). At the tail: the row above the prompt
        // when it's in view; when the prompt sits below the viewport
        // (bump pulled it off) the whole viewport is content and the
        // renderer's default anchor (bottom row) is right; at the very
        // top there is no content to anchor.
        grid.cursor = if !at_tail || first_row >= num::i64_from_usize(self.rows) {
            None
        } else if first_row > 0 {
            Some((0, num::usize_from_i64(first_row) - 1))
        } else {
            None
        };
    }
}

#[cfg(test)]
mod tests;
