use flux_cells::Row;
use flux_core_parser::{ScreenErase, Sink as _};
use flux_core_screenbuffer::{Modes, ScreenBuffer as Core};

use crate::constants::LINE_ROWS_HELD;
use crate::found::Draw;
use crate::grid::{columns, cursor_row, held, line_ends, line_start, row_wraps, total};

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
    pub(crate) fn starts_here(&mut self, core: &mut Core) {
        let top = cursor_row(core);
        core.line_starts_at(core.cursor().row);
        self.is_on(top);
    }

    // The screen was erased: a prompt drawn next is on it.
    pub(crate) fn starts_on_a_clear_screen(&mut self, core: &Core) {
        self.is_on(held(core));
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
    pub(crate) fn holds_the_cursor(&self, core: &mut Core) {
        if let Some(top) = self.top.filter(|top| *top > cursor_row(core)) {
            core.cursor_to_row(top.saturating_sub(held(core)));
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
    pub(crate) fn lines_above(&self, core: &Core) -> Option<usize> {
        let top = self.top.filter(|_| !self.went)?;
        line_ends(core, 0, top).checked_sub(self.lines_before)
    }

    // The screen's row it starts on. None where it starts above the screen.
    pub(crate) fn row(&self, core: &Core) -> Option<usize> {
        let top = self.top.filter(|_| !self.went)?;
        top.checked_sub(held(core))
    }

    // The rest of its line is asked for here.
    fn goes_on_here(&mut self, core: &mut Core) {
        let before = self.top.map_or(0, |top| {
            line_ends(core, top, cursor_row(core)) + self.lines_before
        });
        self.starts_here(core);
        self.lines_before = before;
    }

    pub(crate) fn lines_above_cursor(core: &Core) -> usize {
        line_ends(core, 0, cursor_row(core))
    }

    // How many lines the prompt starts above the cursor's. A line is
    // one at any width, so this is what outlives a new size.
    pub(crate) fn lines_up(&self, core: &Core) -> Option<usize> {
        self.top.map(|top| line_ends(core, top, cursor_row(core)))
    }

    pub(crate) fn is_lines_up(&mut self, core: &Core, lines: Option<usize>) {
        self.top = lines.map(|lines| {
            (0..lines).fold(line_start(core, cursor_row(core)), |start, _| {
                start.checked_sub(1).map_or(0, |end| line_start(core, end))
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
    pub(crate) fn is_erased_below(&mut self, core: &mut Core, draw: Option<Draw>) {
        // The line editor has bracketed paste on while it reads a line,
        // and draws a job's notice in the middle of one: off, it was left,
        // and is asked for a line's rest.
        let was_left = !core.modes().has(Modes::BRACKETED_PASTE);
        if self.top.is_some_and(|top| cursor_row(core) < top) {
            self.starts_here(core);
            return;
        }
        let Some(draw) = draw.filter(|_| core.cursor().column == 0) else {
            return;
        };
        let Some(top) = self.place_of(core, draw) else {
            if was_left || self.lines_before > 0 {
                self.goes_on_here(core);
            } else {
                self.starts_here(core);
            }
            return;
        };
        let above = held(core).saturating_sub(top);
        if !brought_down(core, above) {
            return;
        }
        core.put_cursor(top.saturating_sub(held(core)), 0);
        if above > 0 {
            core.erase_screen(ScreenErase::Below);
        }
    }

    // The row its prompt was on, for a draw that is to go there. The
    // shell is followed, and none given, in two cases. Under a line's
    // end, having gone up no row, it begins a prompt further down: a
    // job's notice came between, or it asks for a line's rest. And where
    // more lines end between its prompt and its cursor than it went up
    // rows, others have written there, and what they did is not the
    // shell's to erase: a row holds no more than one line's end.
    fn place_of(&self, core: &Core, draw: Draw) -> Option<usize> {
        let top = self.top?;
        if draw.under_a_line && draw.up == 0 {
            return None;
        }
        let from = (cursor_row(core) + draw.up).min(total(core) - 1);
        (line_ends(core, top, from) <= draw.up).then_some(top)
    }
}

// Where the cursor is at a prompt, told by its line and how many cells
// into that it is, as neither changes with the width.
//
// The core, as the library before it, loses it at a narrower width where rows under it wrap: it
// moves the cursor up with the rows those push off the screen's top, and
// never above the screen's first row. A prompt of one row is most often
// on that row, with a menu under it.
#[derive(Clone, Copy)]
pub(crate) struct InLine {
    line: usize,
    cells: usize,
}

impl InLine {
    pub(crate) fn of_the_cursor(core: &Core) -> Self {
        let row = cursor_row(core);
        let into = row - line_start(core, row);
        Self {
            line: line_ends(core, 0, row),
            cells: into * columns(core) + core.cursor().column,
        }
    }

    // At a new size: as many of the rows above the screen are brought
    // down as there is room for under the cursor, and it is put back in
    // its line where it was left in another. `gone` are the oldest rows
    // there were, taken out since.
    pub(crate) fn is_kept(self, core: &mut Core, gone: &[Row]) {
        let ended = gone.iter().filter(|row| !row.wraps()).count();
        let row = self.row(core, self.line.saturating_sub(ended));
        let under = total(core) - 1 - row;
        let is_lost = row != cursor_row(core);
        if brought_down(core, under.min(held(core))) && is_lost {
            core.put_cursor(row.saturating_sub(held(core)), self.cells % columns(core));
        }
    }

    fn row(self, core: &Core, lines_above: usize) -> usize {
        let last = total(core) - 1;
        let mut ends = (0..last).filter(|row| !row_wraps(core, *row));
        let end_above = lines_above.checked_sub(1).and_then(|nth| ends.nth(nth));
        let start = end_above.map_or(0, |end| end + 1);
        let rows = (start..last)
            .take_while(|row| row_wraps(core, *row))
            .count();
        start + rows.min(self.cells / columns(core))
    }
}

// The newest rows above the main screen are brought down onto it,
// so many, and as many rows at its foot are cut: whoever calls puts
// the cursor far enough up that none of those it wants goes. Not
// where they are more than a screen can be tall, which is said.
fn brought_down(core: &mut Core, rows: usize) -> bool {
    if u16::try_from(rows).is_err() {
        log::error!("{rows} rows are too many to bring down onto a screen: none is");
        return false;
    }
    core.bring_down(rows);
    true
}
