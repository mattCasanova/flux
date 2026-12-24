use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell as LibraryCell, Flags};
use alacritty_terminal::vte::ansi::{ClearMode, Handler as _};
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
        self.top = Some(row);
        self.went = false;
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

    // How many lines end above it, of all the library holds.
    pub(crate) fn lines_above(&self, grid: &Grid<LibraryCell>) -> Option<usize> {
        let top = self.top.filter(|_| !self.went)?;
        Some(line_ends(grid, 0, top))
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
        let grid = term.grid_mut();
        if self.top.is_some_and(|top| cursor(grid) < top) {
            self.starts_here(grid);
            return;
        }
        let Some(draw) = draw.filter(|_| grid.cursor.point.column == Column(0)) else {
            return;
        };
        let Some(top) = self.place_of(grid, draw) else {
            self.starts_here(grid);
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

// How many of the rows above the screen there is room for between the
// cursor and the screen's foot.
pub(crate) fn room_under_the_cursor(grid: &Grid<LibraryCell>) -> usize {
    let under = grid.total_lines() - 1 - cursor(grid);
    under.min(grid.history_size())
}

// The newest rows above the main screen on a screen so many rows
// taller, which the library brings down for it. Then the size is what
// it was, and rows at the foot are cut: whoever calls leaves the
// cursor far enough up that none of those goes back.
pub(crate) fn with_rows_brought_down(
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
