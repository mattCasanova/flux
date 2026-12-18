//! The blocks across a full-screen program. While it has the screen
//! the main one cannot be read, yet alacritty reflows it at every
//! change of width. The blocks read as the program started are put
//! back when it leaves, by a count that held through every change
//! between:
//!
//! - Only wider (with any change of rows): from the top, as after a
//!   wider main screen, found before the leave settles the history. A
//!   wider screen and a change of rows throw no line away at the top
//!   and join no lines at a stray mark (only a narrower one does), so
//!   the cursor's line is as many lines from the top as the read saw
//!   it, wherever the reflow left the cursor; a cursor no longer on it
//!   split it ([`super::count`]).
//! - Narrower at least once: from the main screen's own cursor.
//!   alacritty may have thrown lines away at the top of a screen that
//!   was not in front, which nothing here can count; the cursor sits
//!   at the start of a blank line after the command's echo, as a shell
//!   leaves it, where no change moves it off its line. A program that
//!   started with the cursor elsewhere may lose its blocks so, each
//!   said where it is lost; with its own text, no block is placed on
//!   another's rows.

use std::cmp::Ordering;

use super::super::TerminalState;
use super::{BlocksRead, FoundBy};

/// How the width changed while a full-screen program had the screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::state) enum WidthUnderAProgram {
    #[default]
    Kept,
    Wider,
    Narrower,
}

impl WidthUnderAProgram {
    /// After one more change, `change` the new width to the old.
    const fn then(self, change: Ordering) -> Self {
        match (self, change) {
            (_, Ordering::Less) | (Self::Narrower, _) => Self::Narrower,
            (_, Ordering::Greater) | (Self::Wider, Ordering::Equal) => Self::Wider,
            (Self::Kept, Ordering::Equal) => Self::Kept,
        }
    }
}

impl TerminalState {
    /// A change of size while a full-screen program has the screen.
    /// The main screen's history is settled, the tracker told what
    /// went, and the view's floor moved, when the program leaves
    /// (`screens_switched`), for the main screen is not in front to be
    /// read now: its history is not the grid's.
    pub(in crate::state) fn resize_under_a_program(&mut self, cols: usize, rows: usize) {
        self.width_under_alt = self.width_under_alt.then(cols.cmp(&self.cols));
        self.set_size(cols, rows);
    }

    /// A full-screen program has given the screen back: the history
    /// settled, and if the width changed while it had the screen, the
    /// blocks found again by the count the changes kept.
    pub(in crate::state) fn find_blocks_after_alt(&mut self) {
        let read = self.blocks_before_alt.take();
        match (std::mem::take(&mut self.width_under_alt), read) {
            (WidthUnderAProgram::Kept, _) => self.settle_history(),
            (WidthUnderAProgram::Wider, Some(mut read)) => {
                self.count_from_the_top(&mut read);
                self.settle_at_a_new_width();
                self.reanchor_spans(read, FoundBy::Bottom);
            }
            (WidthUnderAProgram::Narrower, Some(read)) => {
                self.settle_at_a_new_width();
                self.reanchor_spans(read, FoundBy::Cursor);
            }
            (WidthUnderAProgram::Wider | WidthUnderAProgram::Narrower, None) => {
                self.settle_at_a_new_width();
                // Every request for the screen is seen at its last
                // byte, with the main screen in front, so this should
                // not be: nothing says what the blocks looked like.
                // Their rows are wrong now; marks on wrong rows are
                // worse than none.
                log::error!(
                    "the width changed under a full-screen program whose start was not seen: earlier blocks are no longer marked"
                );
                self.reanchor_spans(BlocksRead::none(), FoundBy::Cursor);
            }
        }
    }

    /// Back on the main screen after a program under which the width
    /// changed: its history settled, and a floor that held history
    /// back put at the screen's top, as after a change of width there,
    /// for the reflow moved every row a cleared screen kept out of
    /// view; its block, when found again, takes it back.
    fn settle_at_a_new_width(&mut self) {
        let holds_back = self.floor_holds_back();
        self.settle_history();
        if holds_back {
            self.view_floor = self.screen_top();
        }
    }
}
