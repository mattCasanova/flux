use flux_cells::Row;
use flux_math::{RowsDown, RowsTall};

use crate::block::Prompted;
use crate::strip::Headed;

// The header of the block a view's top is in, once the strip that says
// it is off that top: the old Flux's sticky header. It stays at the top
// for as long as the view's top is in its block. Only a command's: a
// prompt nothing was run at says nothing of what is under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stuck {
    pub heads: Headed,
    // The first row of the line typed at its prompt, where that line is
    // kept still.
    pub typed: Option<Row>,
    // How much of it is off the view's top, pushed there by what comes
    // up under its block: the next prompt's strip, or the blank.
    pub lift: RowsTall,
}

// Which block a view's top is in, found as the view is laid out from
// its top down.
#[derive(Debug)]
pub(crate) struct Sticking<'a> {
    block: Option<Prompted<'a>>,
    // Where the first thing under the view's top that is not its own
    // has its top.
    ends: Option<RowsDown>,
}

impl<'a> Sticking<'a> {
    pub(crate) const fn in_the_block_of(before: Option<Prompted<'a>>) -> Self {
        Self {
            block: before,
            ends: None,
        }
    }

    // A blank is in no block.
    pub(crate) fn blank(&mut self, top: RowsDown, foot: RowsDown) {
        if top.is_above(foot) {
            self.edge(top, None);
        }
    }

    pub(crate) fn strip(&mut self, top: RowsDown, prompt: Prompted<'a>) {
        self.edge(top, Some(prompt));
    }

    fn edge(&mut self, top: RowsDown, begins: Option<Prompted<'a>>) {
        if top.is_above(RowsDown::NONE) {
            self.block = begins;
        } else if self.ends.is_none() {
            self.ends = Some(top);
        } else {
            // Further down than where the block ends.
        }
    }

    // With strips so tall. `typed` gives the first row of the line so
    // numbered.
    pub(crate) fn stuck<R>(self, strip: RowsTall, typed: R) -> Option<Stuck>
    where
        R: FnOnce(usize) -> Option<Row>,
    {
        let prompt = self.block?;
        let heads = prompt.headed();
        heads.command.as_ref()?;
        // A line with nothing on it takes no row.
        let typed = prompt.typed_line().and_then(typed);
        let typed = typed.filter(|row| !row.cells().is_empty());
        let rows = RowsDown::of_rows(usize::from(typed.is_some()));
        let tall = RowsDown::from(strip).and(rows);
        let lift = self.ends.map_or(RowsDown::NONE, |ends| tall.less(ends));
        // All of it is off where its strip, or the next, is at the top.
        if !lift.is_above(tall) {
            return None;
        }
        let lift = if RowsDown::NONE.is_above(lift) {
            RowsTall::new(lift.get())
        } else {
            RowsTall::NONE
        };
        Some(Stuck { heads, typed, lift })
    }
}
