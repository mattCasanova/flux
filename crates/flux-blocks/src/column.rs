use flux_cells::Row;
use flux_math::{RowPart, RowsDown, RowsTall, RowsUp};

use crate::blank::Blank;
use crate::block::{BlockId, Prompted};
use crate::chunks::{Chunk, Chunks};
use crate::in_view::InView;
use crate::line::Line;
use crate::scrollback::Scrollback;
use crate::strip::Strip;
use crate::stuck::{Sticking, Stuck};
use crate::through::Through;
use crate::view_top::ViewTop;
use crate::wrap::wrap_rows;

// All there is to scroll through, as one column of rows at a
// width, top first: every line kept, under the floor or not,
// wrapped at that width, and under them the rows that have not
// left the screen yet, as they are; and above each prompt a strip,
// where strips have a height (`with_strips`). A view asks this for
// what it shows, and moves through it.
//
// Where what is over the floor is to stand on its view's foot (`on_the_foot`),
// what that falls short of the view is blank, between it and what is under the
// floor: room like any other, so a view scrolled moves over all of it alike.
//
// Nothing here counts every line, and a line is wrapped only to be
// shown: a view's top is found and not walked to, moving it walks the
// lines it crosses, counted, and only the lines in view are wrapped.
#[derive(Debug)]
pub struct Column<'a> {
    chunks: Chunks<'a>,
    strip: RowsTall,
    // A prompt with no strip here, as it is headed elsewhere.
    but_for: Option<BlockId>,
    blank: RowsDown,
}

// So far down from the top of a chunk: the blank where it is the first over
// the floor, its strips and then its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct At {
    chunk: usize,
    down: RowsDown,
}

impl At {
    const fn top_of(chunk: usize) -> Self {
        Self {
            chunk,
            down: RowsDown::NONE,
        }
    }

    fn is_above(self, other: Self) -> bool {
        self.chunk < other.chunk || (self.chunk == other.chunk && self.down.is_above(other.down))
    }
}

impl<'a> Column<'a> {
    pub(crate) fn new(kept: &'a Scrollback, under: &'a [Row], width: u16) -> Self {
        Self {
            chunks: Chunks::new(kept, under, width),
            strip: RowsTall::NONE,
            but_for: None,
            blank: RowsDown::NONE,
        }
    }

    pub(crate) const fn chunks(&self) -> &Chunks<'a> {
        &self.chunks
    }

    // Whether that prompt has a strip here.
    pub(crate) fn heads(&self, prompt: BlockId) -> bool {
        !self.strip.is_none() && Some(prompt) != self.but_for
    }

    // With no height, as until this is asked, there are none.
    #[must_use]
    pub fn with_strips(self, tall: RowsTall) -> Self {
        Self {
            strip: tall,
            ..self
        }
    }

    #[must_use]
    pub fn but_for(self, prompt: Option<BlockId>) -> Self {
        Self {
            but_for: prompt,
            ..self
        }
    }

    // In a view this tall. Asked last, as it goes by the strips.
    #[must_use]
    pub fn on_the_foot(self, room: RowsTall) -> Self {
        let mut left = RowsDown::from(room);
        for chunk in (self.chunks.floor()..=self.chunks.end()).rev() {
            left = left.less(self.tall(chunk));
            if !RowsDown::NONE.is_above(left) {
                return self;
            }
        }
        Self {
            blank: left,
            ..self
        }
    }

    // Where a view this tall has its top with its foot at the column's
    // foot, and the column's top where that fits in it.
    #[must_use]
    pub fn top_of_last(&self, room: RowsTall) -> ViewTop {
        let end = self.chunks.end();
        let foot = At {
            chunk: end,
            down: self.tall(end),
        };
        self.top(self.up(foot, room.into()))
    }

    // Where a view this tall is at rest: its foot at the column's foot,
    // but no further up than the floor.
    #[must_use]
    pub fn rest(&self, room: RowsTall) -> ViewTop {
        let floor = self.top(At::top_of(self.chunks.floor()));
        let from_foot = self.top_of_last(room);
        if self.is_above(floor, from_foot) {
            from_foot
        } else {
            floor
        }
    }

    // What a view this tall shows with its top there. A top
    // whose line has gone is at the oldest thing there is.
    #[must_use]
    pub fn in_view(&self, top: ViewTop, room: RowsTall) -> InView {
        self.in_view_by(top, room, wrap_rows)
    }

    fn in_view_by<W>(&self, top: ViewTop, room: RowsTall, mut wrapped: W) -> InView
    where
        W: FnMut(&Line, u16, usize, usize) -> Vec<Row>,
    {
        let foot = RowsDown::from(room);
        let mut view = InView::default();
        let at = self.at(top);
        let mut down = RowsDown::NONE.less(at.down);
        view.stuck = self.stuck(&at, &mut wrapped);
        for index in at.chunk..=self.chunks.end() {
            let under_the_blank = down.and(self.blank_above(index));
            if down.is_above(under_the_blank) && down.is_above(foot) {
                view.blank = Some(Blank {
                    above_row: view.rows.len(),
                    foot: under_the_blank,
                });
            }
            down = under_the_blank;
            for prompt in self.prompts_above(index) {
                let next = down.and(self.strip.into());
                if RowsDown::NONE.is_above(next) && down.is_above(foot) {
                    view.strips.push(Strip {
                        above_row: view.rows.len(),
                        top: down,
                        heads: prompt.headed(),
                    });
                }
                down = next;
            }
            if !down.is_above(foot) {
                break;
            }
            let (off, part) = RowsDown::NONE.less(down).among(RowsTall::ROW);
            if view.rows.is_empty() && view.strips.is_empty() {
                view.scrolled_off = RowPart::new(part.get());
            }
            let first = down.and(RowsDown::of_rows(off));
            let left = first.rows_above(foot);
            let from = view.rows.len();
            match self.chunks.chunk(index) {
                Chunk::Kept(line) => {
                    down = down.and(RowsDown::of_rows(self.chunks.rows_in(index)));
                    view.rows
                        .extend(wrapped(line, self.chunks.width(), off, left));
                }
                Chunk::Under(under, row) => {
                    down = down.and(RowsDown::of_rows(1));
                    if off == 0 {
                        view.under.get_or_insert((under, view.rows.len()));
                        view.rows.push(row.clone());
                    }
                }
                Chunk::End => {}
            }
            let shown = view.rows.len() - from;
            let starts = (off..off + shown).map(|row| self.chunks.place(index, row));
            view.starts.extend(starts);
            if self.chunks.is_typed(index) {
                view.rows_are_typed(from..view.rows.len());
            }
        }
        view
    }

    // The header that stays at the top of a view whose top is there. Only
    // as far down as that header reaches is looked at: a block may go on
    // for a hundred thousand lines.
    fn stuck<W>(&self, at: &At, wrapped: &mut W) -> Option<Stuck>
    where
        W: FnMut(&Line, u16, usize, usize) -> Vec<Row>,
    {
        let mut sticking = Sticking::in_the_block_of(self.prompt_before(at.chunk));
        let reach = RowsDown::from(self.strip).and(RowsDown::of_rows(1));
        let mut down = RowsDown::NONE.less(at.down);
        for index in at.chunk..=self.chunks.end() {
            if !down.is_above(reach) {
                break;
            }
            let under_the_blank = down.and(self.blank_above(index));
            sticking.blank(down, under_the_blank);
            down = under_the_blank;
            for prompt in self.prompts_above(index) {
                sticking.strip(down, prompt);
                down = down.and(self.strip.into());
            }
            down = down.and(RowsDown::of_rows(self.chunks.rows_in(index)));
        }
        sticking.stuck(self.strip, |line| self.first_row(line, wrapped))
    }

    // The prompt of the block the row above a chunk is in, where a strip
    // is shown for it here.
    fn prompt_before(&self, chunk: usize) -> Option<Prompted<'a>> {
        let before = self.chunks.prompt_before(chunk)?;
        let has_a_strip = !self.strip.is_none() && Some(before.id()) != self.but_for;
        has_a_strip.then_some(before)
    }

    // The first row of the line so numbered, where it is there still.
    fn first_row<W>(&self, line: usize, wrapped: &mut W) -> Option<Row>
    where
        W: FnMut(&Line, u16, usize, usize) -> Vec<Row>,
    {
        match self.chunks.chunk(self.chunks.beginning(line)?) {
            Chunk::Kept(line) => wrapped(line, self.chunks.width(), 0, 1).pop(),
            Chunk::Under(_, row) => Some(row.clone()),
            Chunk::End => None,
        }
    }

    // A view's top moved by some rows: up, toward the oldest line,
    // where `by` is more than none. It stops at the column's top, and
    // at the top of the last thing in it. None where that is where it
    // was.
    #[must_use]
    pub fn moved(&self, from: ViewTop, by: RowsUp) -> Option<ViewTop> {
        let at = self.at(from);
        let to = if by > RowsUp::NONE {
            self.up(at, RowsDown::NONE.less(by.into()))
        } else {
            self.down(at, by.into())
        };
        let to = self.top(to);
        (to != self.top(at)).then_some(to)
    }

    #[must_use]
    pub fn is_above(&self, top: ViewTop, other: ViewTop) -> bool {
        self.at(top).is_above(self.at(other))
    }

    // Of a view this tall with its top there. By the lines' numbers, so it
    // is the same whichever of them have left the screen.
    #[must_use]
    pub fn through(&self, top: ViewTop, room: RowsTall) -> Through {
        let first = self.chunks.place(0, 0).line;
        let end = self.chunks.place(self.chunks.end(), 0);
        let above = |of: ViewTop| of.place.line.saturating_sub(first);
        let at_rest = above(self.rest(room));
        Through {
            above: above(top).min(at_rest),
            at_rest,
            lines: (end.line + usize::from(end.cells > 0)).saturating_sub(first),
        }
    }

    fn prompts_above(&self, chunk: usize) -> impl Iterator<Item = Prompted<'a>> {
        (!self.strip.is_none())
            .then(|| self.chunks.prompts_above(chunk))
            .into_iter()
            .flatten()
            .filter(|prompt| Some(prompt.id()) != self.but_for)
    }

    fn strips_tall(&self, chunk: usize) -> RowsDown {
        RowsDown::of_each(self.prompts_above(chunk).count(), self.strip)
    }

    fn blank_above(&self, chunk: usize) -> RowsDown {
        if chunk == self.chunks.floor() {
            self.blank
        } else {
            RowsDown::NONE
        }
    }

    fn over_its_rows(&self, chunk: usize) -> RowsDown {
        self.blank_above(chunk).and(self.strips_tall(chunk))
    }

    fn tall(&self, chunk: usize) -> RowsDown {
        self.over_its_rows(chunk)
            .and(RowsDown::of_rows(self.chunks.rows_in(chunk)))
    }

    // A top in a strip that is there no more is at the row it stood
    // above, and one whose line has gone is at the column's top.
    fn at(&self, top: ViewTop) -> At {
        self.at_a_strip(top).unwrap_or_else(|| {
            let off = if top.strip.is_none() {
                top.off
            } else {
                RowsDown::NONE
            };
            let Some((chunk, row)) = self.chunks.find(top.place) else {
                return At::top_of(0);
            };
            let above = self.over_its_rows(chunk).and(RowsDown::of_rows(row));
            At {
                chunk,
                down: above.and(off),
            }
        })
    }

    fn at_a_strip(&self, top: ViewTop) -> Option<At> {
        let id = top.strip?;
        let chunk = self.chunks.beginning(top.place.line)?;
        let index = self
            .prompts_above(chunk)
            .position(|prompt| prompt.id() == id)?;
        Some(At {
            chunk,
            down: self
                .blank_above(chunk)
                .and(self.down_a_strip(index, top.off)),
        })
    }

    // No further than its foot, as strips may have been taller when a
    // view was put there.
    fn down_a_strip(&self, index: usize, off: RowsDown) -> RowsDown {
        let foot = RowsDown::from(self.strip);
        let off = if off.is_above(foot) { off } else { foot };
        RowsDown::of_each(index, self.strip).and(off)
    }

    fn top(&self, at: At) -> ViewTop {
        let above = self.over_its_rows(at.chunk);
        let blank = self.blank_above(at.chunk);
        if at.down.is_above(blank) {
            return ViewTop {
                place: self.chunks.place(at.chunk, 0),
                strip: None,
                off: at.down.less(above),
            };
        }
        if at.down.is_above(above) {
            let (index, off) = at.down.less(blank).among(self.strip);
            if let Some(prompt) = self.prompts_above(at.chunk).nth(index) {
                return ViewTop {
                    place: self.chunks.place(at.chunk, 0),
                    strip: Some(prompt.id()),
                    off,
                };
            }
        }
        let (row, off) = at.down.less(above).among(RowsTall::ROW);
        if row > 0 && row >= self.chunks.rows_in(at.chunk) && at.chunk < self.chunks.end() {
            return self.top(At::top_of(at.chunk + 1));
        }
        ViewTop {
            place: self.chunks.place(at.chunk, row),
            strip: None,
            off,
        }
    }

    // The top of the last strip or row.
    fn last(&self) -> At {
        let end = self.chunks.end();
        let blank = self.blank_above(end);
        let strips = self.prompts_above(end).count();
        if strips > 0 || RowsDown::NONE.is_above(blank) {
            return At {
                chunk: end,
                down: blank.and(RowsDown::of_each(strips.saturating_sub(1), self.strip)),
            };
        }
        let Some(chunk) = end.checked_sub(1) else {
            return At::top_of(end);
        };
        At {
            chunk,
            down: self.tall(chunk).less(RowsDown::of_rows(1)),
        }
    }

    // No further than the column's top.
    fn up(&self, from: At, by: RowsDown) -> At {
        let mut chunk = from.chunk;
        let mut down = from.down.less(by);
        while down < RowsDown::NONE {
            let Some(above) = chunk.checked_sub(1) else {
                return At::top_of(0);
            };
            chunk = above;
            down = down.and(self.tall(chunk));
        }
        At { chunk, down }
    }

    fn down(&self, from: At, by: RowsDown) -> At {
        let last = self.last();
        let mut down = from.down.and(by);
        for chunk in from.chunk..=last.chunk {
            let tall = self.tall(chunk);
            if down < tall {
                let to = At { chunk, down };
                return if last.is_above(to) { last } else { to };
            }
            down = down.less(tall);
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use flux_cells::Row;
    use flux_math::{RowPart, RowsTall, RowsUp};

    use super::Column;
    use crate::in_view::InView;
    use crate::scrollback::Scrollback;
    use crate::view_top::ViewTop;
    use crate::wrap::wrap_rows;

    fn numbered(lines: usize) -> Scrollback {
        let mut kept = Scrollback::new(lines);
        let rows: Vec<Row> = (0..lines)
            .map(|number| Row::from(format!("line {number}").as_str()))
            .collect();
        kept.keep(&rows);
        kept
    }

    fn wrapped_for(column: &Column<'_>, top: ViewTop, rows: usize) -> (usize, InView) {
        let mut wrapped: usize = 0;
        let shown = RowsTall::of_rows(rows);
        let view = column.in_view_by(top, shown, |line, width, first, count| {
            wrapped += 1;
            wrap_rows(line, width, first, count)
        });
        (wrapped, view)
    }

    // A pane may hold a hundred thousand lines, and a frame is asked
    // for at every change, wherever its view is.
    #[test]
    fn a_view_wraps_only_the_lines_in_it_however_many_are_kept() {
        let kept = numbered(100_000);
        let column = kept.column(&[], 80);
        let half_way = column
            .moved(column.top_of_last(RowsTall::ROW), RowsUp::new(50_000.0))
            .expect("there are that many rows above the last");
        for (top, first) in [
            (half_way, 49_999_usize),
            (column.rest(RowsTall::of_rows(3)), 99_997),
        ] {
            let (wrapped, view) = wrapped_for(&column, top, 3);
            assert_eq!(wrapped, 3);
            let lines = [0_usize, 1, 2].map(|more| first + more);
            assert_eq!(
                view.rows,
                lines.map(|number| Row::from(format!("line {number}").as_str()))
            );
        }
    }

    // A place's row is counted and not made, so a line is wrapped
    // only to be shown: once, whichever of its rows the view starts
    // at.
    #[test]
    fn a_view_that_starts_in_a_long_line_wraps_it_once() {
        let mut kept = Scrollback::new(10);
        let long = "0123456789".repeat(40);
        kept.keep(&[Row::from(long.as_str()), Row::from("after")]);
        let column = kept.column(&[], 10);
        let after = column.top_of_last(RowsTall::ROW);
        let in_the_long_line = column
            .moved(after, RowsUp::new(17.5))
            .expect("the long line is forty rows");
        assert!(column.is_above(in_the_long_line, after));
        let (wrapped, view) = wrapped_for(&column, in_the_long_line, 2);
        assert_eq!(wrapped, 1);
        assert_eq!(view.scrolled_off, RowPart::new(0.5));
        assert_eq!(view.rows, vec![Row::from("0123456789").wrapping(); 3]);
    }
}
