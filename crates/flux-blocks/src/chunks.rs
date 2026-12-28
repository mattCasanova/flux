use flux_cells::Row;

use crate::block::Prompted;
use crate::line::{Line, cells_in};
use crate::place::Place;
use crate::scrollback::Scrollback;
use crate::wrap::{row_of, rows_at, start_of};

// What a column is made of, top first, with no heights: each line
// kept, which is as many rows as it wraps to; then each row that has not
// left the screen yet, as it is; and last a chunk of no rows, the
// column's end. A prompt starts a line, so a strip stands above a chunk
// and never inside one.
//
// A row of it is named by the `Place` it starts at. The rows under
// the lines kept have places too: each is a row of the line it
// will be kept as, so a place in them is the same place once they
// are kept, for as long as they leave the screen by its top as
// they are. (A program that inserts or deletes lines, scrolls a
// region or erases changes which line a row under them is: a view
// is then a few rows off, which nobody scrolling minds. Whatever
// must stay on its text, a selection, will mind.)
//
// Nothing here goes through every line: a line is found by its number,
// and its rows are counted and not made.
#[derive(Debug)]
pub(crate) struct Chunks<'a> {
    kept: &'a Scrollback,
    under: &'a [Row],
    // Where each row of `under` starts, and where one after them would.
    starts: Vec<Place>,
    width: u16,
}

// What there is to show of a chunk.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Chunk<'a> {
    Kept(&'a Line),
    // Which of the rows under the lines it is.
    Under(usize, &'a Row),
    End,
}

impl<'a> Chunks<'a> {
    pub(crate) fn new(kept: &'a Scrollback, under: &'a [Row], width: u16) -> Self {
        let mut at = kept.foot_of_kept();
        let mut starts = Vec::with_capacity(under.len() + 1);
        for row in under {
            starts.push(at);
            at = if row.wraps() {
                at.further(cells_in(row))
            } else {
                at.next_line()
            };
        }
        starts.push(at);
        Self {
            kept,
            under,
            starts,
            width,
        }
    }

    pub(crate) const fn kept(&self) -> &'a Scrollback {
        self.kept
    }

    pub(crate) const fn width(&self) -> u16 {
        self.width
    }

    pub(crate) fn end(&self) -> usize {
        self.kept.lines.len() + self.under.len()
    }

    // The first over the floor.
    pub(crate) fn floor(&self) -> usize {
        self.kept.under_the_floor()
    }

    pub(crate) fn chunk(&self, index: usize) -> Chunk<'a> {
        if let Some(line) = self.kept.lines.get(index) {
            return Chunk::Kept(line);
        }
        let under = index - self.kept.lines.len();
        self.under
            .get(under)
            .map_or(Chunk::End, |row| Chunk::Under(under, row))
    }

    pub(crate) fn rows_in(&self, index: usize) -> usize {
        match self.chunk(index) {
            Chunk::Kept(line) => rows_at(line, self.width),
            Chunk::Under(..) => 1,
            Chunk::End => 0,
        }
    }

    pub(crate) fn prompts_above(&self, index: usize) -> impl Iterator<Item = Prompted<'a>> {
        self.line_begun_at(index)
            .into_iter()
            .flat_map(|line| self.kept.prompts_at(line))
    }

    // The prompt of the block the row above a chunk is in.
    pub(crate) fn prompt_before(&self, index: usize) -> Option<Prompted<'a>> {
        let place = self.place(index, 0);
        self.kept
            .prompt_before(place.line + usize::from(place.cells > 0))
    }

    pub(crate) fn foot_of_kept(&self) -> Place {
        self.kept.foot_of_kept()
    }

    pub(crate) fn kept_line(&self, line: usize) -> Option<&'a Line> {
        self.kept.lines.get(line.checked_sub(self.kept.gone)?)
    }

    // Those that have not left the screen yet of the line so numbered.
    pub(crate) fn rows_of(&self, line: usize) -> Vec<Row> {
        let rows = self.under.iter().zip(&self.starts);
        rows.skip_while(|(_, start)| start.line < line)
            .take_while(|(_, start)| start.line == line)
            .map(|(row, _)| row.clone())
            .collect()
    }

    // Whether it is a prompt's, with the line typed there.
    pub(crate) fn is_typed(&self, index: usize) -> bool {
        self.kept.is_typed(self.place(index, 0).line)
    }

    // The number of the line that starts with it. None where it goes on
    // with the line above.
    fn line_begun_at(&self, index: usize) -> Option<usize> {
        let place = self.place(index, 0);
        (place.cells == 0).then_some(place.line)
    }

    // The chunk that starts a line, by the line's number.
    pub(crate) fn beginning(&self, line: usize) -> Option<usize> {
        let index = line.checked_sub(self.kept.gone)?;
        if index < self.kept.lines.len() {
            return Some(index);
        }
        let under = self.starts.binary_search(&Place::new(line, 0)).ok()?;
        Some(self.kept.lines.len() + under)
    }

    // The chunk a place is in, and which of its rows: the last that
    // starts at or before it. The end is a row here, of nothing. None
    // where the place's line has gone.
    pub(crate) fn find(&self, place: Place) -> Option<(usize, usize)> {
        let under = self.starts.partition_point(|start| *start <= place);
        if let Some(under) = under.checked_sub(1) {
            return Some((self.kept.lines.len() + under, 0));
        }
        let index = place.line.checked_sub(self.kept.gone)?;
        let line = self.kept.lines.get(index)?;
        Some((index, row_of(line, self.width, place.cells)))
    }

    pub(crate) fn place(&self, index: usize, row: usize) -> Place {
        if let Some(line) = self.kept.lines.get(index) {
            return Place::new(self.kept.gone + index, start_of(line, self.width, row));
        }
        let under = index - self.kept.lines.len();
        self.starts.get(under).copied().unwrap_or_else(|| {
            log::error!("{index} is no chunk of its column: it is taken as the column's end");
            self.kept.foot_of_kept()
        })
    }
}
