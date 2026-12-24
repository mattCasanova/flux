use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell as LibraryCell, Flags};
use alacritty_terminal::vte::ansi::{ClearMode, Handler as _};
use flux_cells::Row;
use flux_math::GridSize;

use crate::constants::LINE_ROWS_HELD;
use crate::listener::Listener;
use crate::on_screen::above_the_cursor;
use crate::rows::wraps;
use crate::size::Lines;
use crate::zsh_draw::Draw;

// The row a shell's prompt starts on, kept so that a prompt drawn
// again lands on the one before it.
//
// A shell that is told a new size draws its prompt again: up as many
// rows as its cursor was under the prompt's first, back to the first
// column, an erase of all from there down, and the prompt. The count
// is of rows at the width it last drew at, and the screen has wrapped
// them again since. Told many sizes at once it draws as many times,
// each for a width the screen has left. So the count is followed only
// where others have written under the prompt (`place_of`): else what
// the shell is after is known, and its erase is done there.
//
// The row is counted from the oldest the library holds, so rows that
// leave the screen's top do not move it.
#[derive(Debug, Default)]
pub(crate) struct Prompt {
    // None after a new size behind the alternate screen, where the
    // main one cannot be read: the shell's next draw says it.
    top: Option<usize>,
    // That row has been lifted since, so `top` is only the oldest row
    // there is.
    went: bool,
    // How many lines end between where the prompt began and that row. A
    // line whose rest is asked for (`for>`) is drawn a row at a time, and
    // drawn again from its last: the rows above are the prompt's still.
    lines_before: usize,
}

impl Prompt {
    // The cursor is where a prompt starts, which is a line's start.
    pub(crate) fn starts_here(&mut self, grid: &mut Grid<LibraryCell>) {
        let top = cursor(grid);
        if let Some(above) = top.checked_sub(1) {
            let last = Column(grid.columns() - 1);
            let above = line(grid, above);
            grid[above][last].flags.remove(Flags::WRAPLINE);
        }
        self.is_on(top);
    }

    // The screen was erased: a prompt drawn next is on it.
    pub(crate) fn starts_on_a_clear_screen(&mut self, grid: &Grid<LibraryCell>) {
        self.is_on(grid.history_size());
    }

    const fn is_on(&mut self, row: usize) {
        *self = Self {
            top: Some(row),
            went: false,
            lines_before: 0,
        };
    }

    // A shell that has drawn for a narrower screen than there is goes
    // back up more rows than it wrote, onto what is above its prompt,
    // and may write there.
    pub(crate) fn holds_the_cursor(&self, grid: &mut Grid<LibraryCell>) {
        if let Some(top) = self.top.filter(|top| *top > cursor(grid)) {
            grid.cursor.point.line = line(grid, top);
        }
    }

    pub(crate) fn oldest_went(&mut self, count: usize) {
        self.went |= self.top.is_some_and(|top| top < count);
        self.top = self.top.map(|top| top.saturating_sub(count));
    }

    // How many of the rows above the screen a lift may take: none of
    // the prompt's, which its shell may draw again, while they are
    // few. With more, something else has been printed under it.
    pub(crate) const fn may_go(&self, waiting: usize) -> usize {
        match self.top {
            Some(top) if waiting.saturating_sub(top) < LINE_ROWS_HELD => top,
            _ => waiting,
        }
    }

    // How many lines end above where it began, of all the library holds.
    pub(crate) fn lines_above(&self, grid: &Grid<LibraryCell>) -> Option<usize> {
        let top = self.top.filter(|_| !self.went)?;
        line_ends(grid, 0, top).checked_sub(self.lines_before)
    }

    // The screen's row it starts on. None where it starts above the screen.
    pub(crate) fn row(&self, grid: &Grid<LibraryCell>) -> Option<usize> {
        let top = self.top.filter(|_| !self.went)?;
        top.checked_sub(grid.history_size())
    }

    // The rest of its line is asked for here.
    fn goes_on_here(&mut self, grid: &mut Grid<LibraryCell>) {
        let before = self.top.map_or(0, |top| {
            line_ends(grid, top, cursor(grid)) + self.lines_before
        });
        self.starts_here(grid);
        self.lines_before = before;
    }

    pub(crate) fn lines_above_cursor(grid: &Grid<LibraryCell>) -> usize {
        line_ends(grid, 0, cursor(grid))
    }

    // How many lines the prompt starts above the cursor's. A line is
    // one at any width, so this is what outlives a new size.
    pub(crate) fn lines_up(&self, grid: &Grid<LibraryCell>) -> Option<usize> {
        self.top.map(|top| line_ends(grid, top, cursor(grid)))
    }

    pub(crate) fn is_lines_up(&mut self, grid: &Grid<LibraryCell>, lines: Option<usize>) {
        self.top = lines.map(|lines| {
            (0..lines).fold(line_start(grid, cursor(grid)), |start, _| {
                start.checked_sub(1).map_or(0, |end| line_start(grid, end))
            })
        });
    }

    // All from the cursor down is about to be erased, and a prompt
    // drawn there where it is a shell's `draw`: then the cursor is put
    // where its prompt was. A prompt taller than the screen starts above
    // it: those rows are brought down and erased here, as the erase that
    // comes reaches no row above the screen.
    //
    // An erase from above the prompt takes the prompt with it, as a
    // clear of the screen by its two halves does (`CSI H`, `CSI J`): it
    // is drawn next where that began.
    pub(crate) fn is_erased_below(
        &mut self,
        term: &mut Term<Listener>,
        size: GridSize,
        draw: Option<Draw>,
    ) {
        // The line editor has bracketed paste on while it reads a line,
        // and draws a job's notice in the middle of one: off, it was left,
        // and is asked for a line's rest.
        let was_left = !term.mode().contains(TermMode::BRACKETED_PASTE);
        let grid = term.grid_mut();
        if self.top.is_some_and(|top| cursor(grid) < top) {
            self.starts_here(grid);
            return;
        }
        let Some(draw) = draw.filter(|_| grid.cursor.point.column == Column(0)) else {
            return;
        };
        let Some(top) = self.place_of(grid, draw) else {
            if was_left || self.lines_before > 0 {
                self.goes_on_here(grid);
            } else {
                self.starts_here(grid);
            }
            return;
        };
        let above = term.grid().history_size().saturating_sub(top);
        with_rows_brought_down(term, size, above, |taller| {
            go_to(taller.grid_mut(), top);
            if above > 0 {
                taller.clear_screen(ClearMode::Below);
            }
        });
    }

    // The row its prompt was on, for a draw that is to go there. The
    // shell is followed, and none given, in two cases. Under a line's
    // end, having gone up no row, it begins a prompt further down: a
    // job's notice came between, or it asks for a line's rest. And where
    // more lines end between its prompt and its cursor than it went up
    // rows, others have written there, and what they did is not the
    // shell's to erase: a row holds no more than one line's end.
    fn place_of(&self, grid: &Grid<LibraryCell>, draw: Draw) -> Option<usize> {
        let top = self.top?;
        if draw.under_a_line && draw.up == 0 {
            return None;
        }
        let from = (cursor(grid) + draw.up).min(grid.total_lines() - 1);
        (line_ends(grid, top, from) <= draw.up).then_some(top)
    }
}

// Where the cursor is at a prompt, told by its line and how many cells
// into that it is, as neither changes with the width.
//
// The library loses it at a narrower width where rows under it wrap: it
// moves the cursor up with the rows those push off the screen's top, and
// never above the screen's first row. A prompt of one row is most often
// on that row, with a menu under it.
#[derive(Clone, Copy)]
pub(crate) struct InLine {
    line: usize,
    cells: usize,
}

impl InLine {
    pub(crate) fn of_the_cursor(grid: &Grid<LibraryCell>) -> Self {
        let row = cursor(grid);
        let into = row - line_start(grid, row);
        Self {
            line: line_ends(grid, 0, row),
            cells: into * grid.columns() + grid.cursor.point.column.0,
        }
    }

    // At a new size: as many of the rows above the screen are brought
    // down as there is room for under the cursor, and it is put back in
    // its line where it was left in another. `gone` are the oldest rows
    // there were, taken out since.
    pub(crate) fn is_kept(self, term: &mut Term<Listener>, size: GridSize, gone: &[Row]) {
        let grid = term.grid();
        let ended = gone.iter().filter(|row| !row.wraps()).count();
        let row = self.row(grid, self.line.saturating_sub(ended));
        let under = grid.total_lines() - 1 - row;
        let is_lost = row != cursor(grid);
        with_rows_brought_down(term, size, under.min(grid.history_size()), |taller| {
            if is_lost {
                let columns = taller.columns();
                go_to(taller.grid_mut(), row);
                taller.grid_mut().cursor.point.column = Column(self.cells % columns);
            }
        });
    }

    fn row(self, grid: &Grid<LibraryCell>, lines_above: usize) -> usize {
        let last = grid.total_lines() - 1;
        let mut ends = (0..last).filter(|row| !wraps(&grid[line(grid, *row)]));
        let end_above = lines_above.checked_sub(1).and_then(|nth| ends.nth(nth));
        let start = end_above.map_or(0, |end| end + 1);
        let rows = (start..last)
            .take_while(|row| wraps(&grid[line(grid, *row)]))
            .count();
        start + rows.min(self.cells / grid.columns())
    }
}

// The newest rows above the main screen on a screen so many rows
// taller, which the library brings down for it. Then the size is what
// it was, and rows at the foot are cut: whoever calls leaves the
// cursor far enough up that none of those goes back.
fn with_rows_brought_down(
    term: &mut Term<Listener>,
    size: GridSize,
    rows: usize,
    change: impl FnOnce(&mut Term<Listener>),
) {
    let Ok(more) = u16::try_from(rows) else {
        log::error!("{rows} rows are too many to bring down onto a screen: none is");
        return;
    };
    term.resize(Lines(GridSize {
        rows: size.rows.saturating_add(more),
        ..size
    }));
    change(term);
    term.resize(Lines(size));
}

fn go_to(grid: &mut Grid<LibraryCell>, row: usize) {
    grid.cursor.point = Point::new(line(grid, row), Column(0));
    grid.cursor.input_needs_wrap = false;
}

fn cursor(grid: &Grid<LibraryCell>) -> usize {
    grid.history_size() + above_the_cursor(grid)
}

fn line(grid: &Grid<LibraryCell>, row: usize) -> Line {
    grid.topmost_line() + row
}

fn line_ends(grid: &Grid<LibraryCell>, from: usize, to: usize) -> usize {
    (from..to)
        .filter(|row| !wraps(&grid[line(grid, *row)]))
        .count()
}

fn line_start(grid: &Grid<LibraryCell>, row: usize) -> usize {
    let goes_on = |above: &usize| wraps(&grid[line(grid, *above)]);
    row - (0..row).rev().take_while(goes_on).count()
}
