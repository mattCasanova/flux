use std::collections::VecDeque;
use std::fmt;

use flux_cells::Row;

use crate::block::{Block, Blocks};
use crate::column::Column;
use crate::command::{CommandLine, End, HiddenBytes};
use crate::join::join;
use crate::line::Line;
use crate::place::Place;
use crate::wrap::wrap;

// The lines a terminal keeps of what has left its screen's top,
// oldest first. Rows come in as a screen gives them up (`keep`) and
// are kept as lines, at no width: what is drawn of them is wrapped
// at the width of the moment (`foot`, and `column` for a view
// scrolled to a place).
//
// It holds `budget` lines and no more: past that the oldest go. A
// line has a number, counted from the first line ever kept, which
// is its own for as long as it is kept: a place named by it stays
// true while the oldest go (`Place`).
//
// The lines are in blocks, one for each command and one for what lies
// between two (`Block`). A block is told where its first line is and
// nothing else here knows of it, so a view goes through the lines as
// one list.
//
// Lines before its floor are kept, and a view at rest does not
// show them: a program that erased its screen is not shown what
// was above the erase, until something scrolls there.
pub struct Scrollback {
    pub(crate) lines: VecDeque<Line>,
    blocks: Blocks,
    budget: usize,
    // How many lines have gone since it was made, past the budget
    // or wiped: the number of the oldest line kept.
    pub(crate) gone: usize,
    // The number of the first line over the floor. It is a line's
    // number, so the floor stays under its line as the oldest go.
    floor: usize,
    // That the oldest lines go has been said, since the last time
    // there was room.
    said_full: bool,
}

impl Scrollback {
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            blocks: Blocks::default(),
            budget,
            gone: 0,
            floor: 0,
            said_full: false,
        }
    }

    // Rows a screen gave up, oldest first, each newer than every
    // row kept before. The screen's `lift` takes rows out of it,
    // and this takes them in. They are joined into lines (`join`): the
    // first goes on with the last line kept where that one is open.
    // Past the budget the oldest lines go, which is said once for
    // as long as it goes on and not once a line.
    pub fn keep(&mut self, rows: &[Row]) {
        if rows.is_empty() {
            return;
        }
        let open = self
            .lines
            .back()
            .is_some_and(Line::is_open)
            .then(|| self.lines.pop_back())
            .flatten();
        if open.is_none() {
            self.blocks.take_lines_from(self.next_number());
        }
        self.lines.extend(join(open, rows));
        self.hold_to_the_budget();
    }

    // A command starts. The rows its mark took off the screen came
    // before it, and are kept in what was open. A command that still
    // runs has ended, and how is not known: its end was missed.
    pub fn start(&mut self, rows: &[Row], line: CommandLine, folder: Option<HiddenBytes>) {
        self.keep_to_the_mark(rows);
        self.blocks.start(line, folder, self.next_number());
    }

    // A command ends with the rows its mark took off the screen. With
    // none running the rows are kept all the same, and nothing ends.
    pub fn end(&mut self, rows: &[Row], end: End) {
        self.keep_to_the_mark(rows);
        self.blocks.end(end);
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.blocks.is_running()
    }

    // A mark is a line's end, and a screen that has no row left to
    // give at one cannot say so.
    fn keep_to_the_mark(&mut self, rows: &[Row]) {
        self.keep(rows);
        if let Some(last) = self.lines.back_mut() {
            last.end();
        }
    }

    pub fn set_budget(&mut self, lines: usize) {
        self.budget = lines;
        self.hold_to_the_budget();
    }

    fn hold_to_the_budget(&mut self) {
        let over = self.lines.len().saturating_sub(self.budget);
        if over == 0 {
            return;
        }
        self.oldest_go(over);
        if !self.said_full {
            self.said_full = true;
            log::debug!(
                "the scrollback holds its {} lines: from here on the oldest go as new ones come",
                self.budget
            );
        }
    }

    fn oldest_go(&mut self, count: usize) {
        drop(self.lines.drain(..count));
        self.gone += count;
        self.blocks.lines_went(self.gone, self.next_number());
    }

    // The blocks the lines are in, oldest first.
    pub fn blocks(&self) -> impl Iterator<Item = Block<'_>> {
        self.blocks.iter(self, self.next_number())
    }

    // Every line kept, under the floor or not, oldest first.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &Line> {
        self.lines.iter()
    }

    // The floor is put after the last line kept: every line there
    // is now is kept and is under it. Lines kept after this are
    // over it.
    pub fn floor_here(&mut self) {
        self.floor = self.next_number();
    }

    // Every line goes, and the floor with them. The lines kept
    // after this are numbered on from those that went, so a place
    // in what was wiped is a place in a line that is gone. Every
    // block goes but one whose command runs.
    pub fn wipe(&mut self) {
        self.gone = self.next_number();
        self.blocks.only_one_that_runs();
        self.lines.clear();
        self.lines.shrink_to_fit();
        self.floor = self.gone;
        self.said_full = false;
    }

    // Every line above the one a place is in goes: a wipe that
    // leaves what a view with its top there shows.
    pub fn wipe_above(&mut self, place: Place) {
        if place >= self.foot_of_kept() {
            self.wipe();
            return;
        }
        self.oldest_go(place.line.saturating_sub(self.gone));
        self.said_full = false;
    }

    // The newest rows of the lines over the floor, `rows` of them
    // at most, top first and `width` cells wide: what a view at
    // rest shows of the lines kept. Only the lines it shows are
    // wrapped, so what a frame costs does not turn on how many
    // lines are kept.
    #[must_use]
    pub fn foot(&self, width: u16, rows: usize) -> Vec<Row> {
        self.foot_by(width, rows, wrap)
    }

    fn foot_by<W>(&self, width: u16, rows: usize, mut wrapped: W) -> Vec<Row>
    where
        W: FnMut(&Line, u16) -> Vec<Row>,
    {
        let mut have: usize = 0;
        let mut newest_first = Vec::new();
        let over_the_floor = self.lines.len().saturating_sub(self.under_the_floor());
        for line in self.lines.iter().rev().take(over_the_floor) {
            if have >= rows {
                break;
            }
            let mut of_line = wrapped(line, width);
            let more = of_line.len().saturating_sub(rows - have);
            drop(of_line.drain(..more));
            have += of_line.len();
            newest_first.push(of_line);
        }
        newest_first.into_iter().rev().flatten().collect()
    }

    // The lines kept, and under them the rows that have not left
    // the screen yet, as one column `width` cells wide: what a
    // view scrolled off its rest is asked of. `under` is those
    // rows, oldest first, the first of them the row after the last
    // row kept.
    #[must_use]
    pub fn column<'a>(&'a self, under: &'a [Row], width: u16) -> Column<'a> {
        Column::new(self, under, width)
    }

    // Where the floor is: the first row over it, which is the row a
    // view at rest starts at where all that is over the floor fits
    // in it. The rows under the lines kept are never under the
    // floor, a line's rest that goes on from a line under it among
    // them: so it is no further down than where those start.
    #[must_use]
    pub fn floor(&self) -> Place {
        Place::new(self.floor.max(self.gone), 0).min(self.foot_of_kept())
    }

    // Where the first row under the lines kept starts: on from the
    // last line where that one is open, and a line of its own where
    // it is not.
    pub(crate) fn foot_of_kept(&self) -> Place {
        let kept = self.next_number();
        match self.lines.back() {
            Some(last) if last.is_open() => Place::new(kept.saturating_sub(1), last.cells()),
            _ => Place::new(kept, 0),
        }
    }

    // The number the next line kept will have.
    fn next_number(&self) -> usize {
        self.gone + self.lines.len()
    }

    const fn under_the_floor(&self) -> usize {
        self.floor.saturating_sub(self.gone)
    }
}

// How many lines, and none of them: a line is what a program
// printed, and no line of the log may hold that.
impl fmt::Debug for Scrollback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scrollback")
            .field("lines", &self.lines.len())
            .field("blocks", &self.blocks.len())
            .field("budget", &self.budget)
            .field("gone", &self.gone)
            .field("floor", &self.floor)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use flux_cells::Row;

    use super::Scrollback;
    use crate::wrap::wrap;

    fn numbered(lines: usize) -> Scrollback {
        let mut kept = Scrollback::new(lines);
        let rows: Vec<Row> = (0..lines)
            .map(|number| Row::from(format!("line {number}").as_str()))
            .collect();
        kept.keep(&rows);
        kept
    }

    fn wrapped_for(kept: &Scrollback, rows: usize) -> (usize, Vec<Row>) {
        let mut wrapped: usize = 0;
        let rows = kept.foot_by(80, rows, |line, width| {
            wrapped += 1;
            wrap(line, width)
        });
        (wrapped, rows)
    }

    // A pane may hold a hundred thousand lines, and a frame is asked
    // for at every change.
    #[test]
    fn the_foot_wraps_only_the_lines_it_shows_however_many_are_kept() {
        let kept = numbered(100_000);
        let (wrapped, rows) = wrapped_for(&kept, 24);
        assert_eq!(wrapped, 24);
        assert_eq!(rows.len(), 24);
        assert_eq!(rows.last(), Some(&Row::from("line 99999")));
    }

    #[test]
    fn a_foot_of_no_rows_wraps_nothing() {
        let kept = numbered(10);
        assert_eq!(wrapped_for(&kept, 0), (0, Vec::new()));
    }
}
