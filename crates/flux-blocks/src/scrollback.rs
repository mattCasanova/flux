use std::collections::VecDeque;
use std::fmt;

use flux_cells::Row;

use crate::join::join;
use crate::line::Line;
use crate::wrap::{rows_at, wrap};

// The lines a terminal keeps of what has left its screen's top,
// oldest first. Rows come in as a screen gives them up (`keep`) and
// are kept as lines, at no width: what is drawn of them is wrapped
// at the width of the moment (`in_view`).
//
// It holds `budget` lines and no more: past that the oldest go.
// Lines before its floor are kept and are not in view: a program
// that erased its screen is not shown what was above the erase,
// until something scrolls there.
pub struct Scrollback {
    lines: VecDeque<Line>,
    budget: usize,
    // How many of the lines, from the oldest, are under the floor.
    floor: usize,
    // That the oldest lines go has been said, since the last time
    // there was room.
    said_full: bool,
}

// What to give of the lines kept: rows `width` cells wide, `rows`
// of them at most, the last of them `up` rows above the last row
// there is. `up` is none where the newest rows are wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub width: u16,
    pub rows: usize,
    pub up: usize,
}

impl Scrollback {
    #[must_use]
    pub const fn new(budget: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            budget,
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
        self.lines.extend(join(open, rows));
        let over = self.lines.len().saturating_sub(self.budget);
        if over == 0 {
            return;
        }
        drop(self.lines.drain(..over));
        self.floor = self.floor.saturating_sub(over);
        if !self.said_full {
            self.said_full = true;
            log::debug!(
                "the scrollback holds its {} lines: from here on the oldest go as new ones come",
                self.budget
            );
        }
    }

    // Every line kept, under the floor or not, oldest first.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = &Line> {
        self.lines.iter()
    }

    // The floor is put after the last line kept: every line there
    // is now is kept and is not in view. Lines kept after this
    // are.
    pub fn floor_here(&mut self) {
        self.floor = self.lines.len();
    }

    // Every line goes, and the floor with them.
    pub fn wipe(&mut self) {
        self.lines.clear();
        self.lines.shrink_to_fit();
        self.floor = 0;
        self.said_full = false;
    }

    // The rows of a view, top first: of the lines since the floor
    // and no other. Only the lines the view shows are wrapped, so
    // what a frame costs does not turn on how many lines are kept;
    // the lines under a view that is some way up are counted, a
    // span at a time, and not wrapped.
    #[must_use]
    pub fn in_view(&self, view: View) -> Vec<Row> {
        self.in_view_by(view, wrap)
    }

    fn in_view_by<W>(&self, view: View, mut wrapped: W) -> Vec<Row>
    where
        W: FnMut(&Line, u16) -> Vec<Row>,
    {
        let mut under = view.up;
        let mut have: usize = 0;
        let mut newest_first = Vec::new();
        for line in self.shown().rev() {
            if have >= view.rows {
                break;
            }
            if under > 0 {
                let all = rows_at(line, view.width);
                if all <= under {
                    under -= all;
                    continue;
                }
            }
            let mut rows = wrapped(line, view.width);
            rows.truncate(rows.len().saturating_sub(under));
            under = 0;
            let more = rows.len().saturating_sub(view.rows - have);
            drop(rows.drain(..more));
            have += rows.len();
            newest_first.push(rows);
        }
        newest_first.into_iter().rev().flatten().collect()
    }

    fn shown(&self) -> impl DoubleEndedIterator<Item = &Line> {
        self.lines.iter().skip(self.floor)
    }
}

// How many lines, and none of them: a line is what a program
// printed, and no line of the log may hold that.
impl fmt::Debug for Scrollback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scrollback")
            .field("lines", &self.lines.len())
            .field("budget", &self.budget)
            .field("floor", &self.floor)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use flux_cells::Row;

    use super::{Scrollback, View};
    use crate::wrap::wrap;

    fn numbered(lines: usize) -> Scrollback {
        let mut kept = Scrollback::new(lines);
        let rows: Vec<Row> = (0..lines)
            .map(|number| Row::from(format!("line {number}").as_str()))
            .collect();
        kept.keep(&rows);
        kept
    }

    fn wrapped_for(kept: &Scrollback, view: View) -> (usize, Vec<Row>) {
        let mut wrapped: usize = 0;
        let rows = kept.in_view_by(view, |line, width| {
            wrapped += 1;
            wrap(line, width)
        });
        (wrapped, rows)
    }

    // A pane may hold a hundred thousand lines, and a frame is asked
    // for at every change.
    #[test]
    fn a_view_wraps_only_the_lines_it_shows_however_many_are_kept() {
        let kept = numbered(100_000);
        let view = View {
            width: 80,
            rows: 24,
            up: 0,
        };
        let (wrapped, rows) = wrapped_for(&kept, view);
        assert_eq!(wrapped, 24);
        assert_eq!(rows.len(), 24);
        assert_eq!(rows.last(), Some(&Row::from("line 99999")));
    }

    #[test]
    fn a_view_some_way_up_wraps_only_its_own_lines_too() {
        let kept = numbered(100_000);
        let view = View {
            width: 80,
            rows: 3,
            up: 50_000,
        };
        let (wrapped, rows) = wrapped_for(&kept, view);
        assert_eq!(wrapped, 3);
        assert_eq!(
            rows,
            [
                Row::from("line 49997"),
                Row::from("line 49998"),
                Row::from("line 49999")
            ]
        );
    }

    #[test]
    fn a_view_of_no_rows_wraps_nothing() {
        let kept = numbered(10);
        let view = View {
            width: 80,
            rows: 0,
            up: 0,
        };
        assert_eq!(wrapped_for(&kept, view), (0, Vec::new()));
    }
}
