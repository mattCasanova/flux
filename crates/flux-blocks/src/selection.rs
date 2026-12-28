use std::ops::Range;

use flux_cells::{Row, is_of_a_word};

use crate::block::BlockId;
use crate::block_text::{self, BlockOffers, BlockPart, BlockText};
use crate::column::Column;
use crate::join::join;
use crate::line::Line;
use crate::picking::{self, Beside};
use crate::place::Place;
use crate::view_top::ViewTop;

// How much a selection takes at each of its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Character,
    Word,
    Line,
}

// What a person marks in a column, from where they began to where they are
// now, which may be before that. By characters a place is one between two
// cells; by words and by lines it is one in what is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    began: Place,
    now: Place,
    by: By,
}

impl Selection {
    #[must_use]
    pub const fn begun(at: Place, by: By) -> Self {
        Self {
            began: at,
            now: at,
            by,
        }
    }

    #[must_use]
    pub const fn to(self, now: Place) -> Self {
        Self { now, ..self }
    }
}

// A character of a line: the cells of the line it is on, and itself.
pub(crate) type On = (Range<usize>, char);

impl Column<'_> {
    // What a block has to copy, and its text (`block_text.rs`). Each is None
    // where the block's prompt has gone.
    #[must_use]
    pub fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        block_text::offers(self, prompt)
    }

    #[must_use]
    pub fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        block_text::text(self, prompt, part)
    }

    // The block to pick beside the one picked, a view with its top on a
    // block's strip, and the newest block whose command has ended
    // (`picking.rs`).
    #[must_use]
    pub fn block_beside(&self, picked: Option<BlockId>, way: Beside) -> Option<BlockId> {
        picking::beside(self, picked, way)
    }

    #[must_use]
    pub fn top_of(&self, prompt: BlockId) -> Option<ViewTop> {
        picking::top_of(self, prompt)
    }

    #[must_use]
    pub fn last_ended(&self) -> Option<BlockId> {
        picking::last_ended(self)
    }

    // The text it takes, as places it keeps: what is written on after it is
    // no part of it. None where it takes nothing, or its line is gone.
    #[must_use]
    pub fn selected(&self, selection: Selection) -> Option<Range<Place>> {
        let Selection { began, now, by } = selection;
        let (first, last) = if now < began {
            (now, began)
        } else {
            (began, now)
        };
        let taken = match by {
            By::Character => self.on_a_character(first, false)..self.on_a_character(last, true),
            By::Word => self.word_at(first).start..self.word_at(last).end,
            By::Line => line_at(first).start..line_at(last).end,
        };
        (taken.start < taken.end && self.has(taken.start)).then_some(taken)
    }

    // Whether the line a place is in is there yet.
    #[must_use]
    pub fn has(&self, place: Place) -> bool {
        self.chunks().find(place).is_some()
    }

    // Where the rows that have not left the screen begin.
    #[must_use]
    pub fn first_not_kept(&self) -> Place {
        self.chunks().foot_of_kept()
    }

    // A line for each line, whatever rows it is on, with no blanks at the end
    // of one that is taken to its end.
    #[must_use]
    pub fn text(&self, range: &Range<Place>) -> String {
        let mut text = String::new();
        for line in range.start.line..=range.end.line {
            let from = if line == range.start.line {
                range.start.cells
            } else {
                0
            };
            let to = if line == range.end.line {
                range.end.cells
            } else {
                usize::MAX
            };
            let characters = self.characters_of(line);
            let is_whole = characters.last().is_none_or(|(on, _)| on.end <= to);
            let begins = text.len();
            let taken = characters
                .into_iter()
                .filter(|(on, _)| on.start >= from && on.start < to);
            text.extend(taken.map(|(_, character)| character));
            if is_whole {
                let kept = text.get(begins..).map_or(0, |own| own.trim_end().len());
                text.truncate(begins + kept);
            }
            if line < range.end.line {
                text.push('\n');
            }
        }
        text
    }

    // One in the middle of a wide character goes to the side it leaves out
    // no part of.
    fn on_a_character(&self, place: Place, forward: bool) -> Place {
        let characters = self.characters_of(place.line);
        let is_over = |(on, _): &&On| on.start < place.cells && place.cells < on.end;
        let over = characters.iter().find(is_over);
        let cells = over.map(|(on, _)| if forward { on.end } else { on.start });
        Place::new(place.line, cells.unwrap_or(place.cells))
    }

    // Characters side by side that are of a word, or blanks side by side, or
    // one other alone. Past a line's end it is nothing.
    fn word_at(&self, place: Place) -> Range<Place> {
        let characters = self.characters_of(place.line);
        let at = characters
            .iter()
            .position(|(on, _)| on.contains(&place.cells));
        let Some(at) = at else {
            return place..place;
        };
        let kind = |index: usize| {
            let (_, character) = characters.get(index)?;
            if is_of_a_word(*character) {
                Some(true)
            } else {
                character.is_whitespace().then_some(false)
            }
        };
        let its = kind(at);
        let is_beside = |index: &usize| its.is_some() && kind(*index) == its;
        let first = (0..at).rev().take_while(is_beside).last().unwrap_or(at);
        let last = (at + 1..characters.len()).take_while(is_beside).last();
        let last = last.unwrap_or(at);
        let cells = |index: usize| characters.get(index).map_or(0..0, |(on, _)| on.clone());
        Place::new(place.line, cells(first).start)..Place::new(place.line, cells(last).end)
    }

    // Of a line by its number: what is kept of it, and what goes on under
    // that.
    pub(crate) fn characters_of(&self, line: usize) -> Vec<On> {
        let under = join(None, &self.chunks().rows_of(line));
        let mut cells = 0;
        self.chunks()
            .kept_line(line)
            .into_iter()
            .chain(under.first())
            .flat_map(Line::characters)
            .map(|(character, span)| {
                let start = cells;
                cells += span.cells_each();
                (start..cells, character)
            })
            .collect()
    }
}

// To the start of the next, so that it is a whole line when pasted: the old
// Flux's.
const fn line_at(place: Place) -> Range<Place> {
    Place::new(place.line, 0)..place.next_line()
}

// Which columns of rows are taken, by the place each starts at. A row that
// ends its line is taken to its width where the line's end is.
pub(crate) fn columns_taken<'a>(
    rows: impl Iterator<Item = (Place, &'a Row)>,
    taken: &Range<Place>,
    width: u16,
) -> Vec<(usize, Range<u16>)> {
    let columns = |(start, row): (Place, &Row)| -> Option<Range<u16>> {
        let len = u16::try_from(row.cells().len()).unwrap_or(u16::MAX);
        let (first, end) = (&taken.start, &taken.end);
        let is_over = first.line > start.line || end.line < start.line;
        if is_over {
            return None;
        }
        let into = |place: &Place| {
            let cells = place.cells.saturating_sub(start.cells);
            u16::try_from(cells).unwrap_or(u16::MAX)
        };
        let from = if first.line < start.line {
            0
        } else {
            into(first)
        };
        let goes_on = end.line > start.line;
        let to = if goes_on && !row.wraps() {
            width
        } else if goes_on {
            len
        } else {
            into(end).min(if row.wraps() { len } else { width })
        };
        (from < to).then_some(from..to)
    };
    rows.map(columns)
        .enumerate()
        .filter_map(|(index, columns)| Some((index, columns?)))
        .collect()
}
