//! The header that sticks to the top of the view (#28): the header of
//! the block the view's top row is in, once it is scrolled off above.
//! A block Flux heads sticks as it shows: its heading over its
//! command; the next block's header, coming up under it, pushes it
//! out a row at a time.

use alacritty_terminal::grid::Dimensions;
use flux_types::{StickyHeader, num};

use super::heading::{header_top, heading, heads_itself};
use crate::spans::{AbsRow, Span};
use crate::state::TerminalState;

/// The rows a header Flux heads sticks with: its heading and its
/// command.
const HEADED_ROWS: AbsRow = 2;

/// Whether `span`'s header sticks with the view's top at absolute row
/// `top`: the top is in the block, under the header's first row (all
/// of the header, when the shell drew a prompt).
fn sticks_at(span: &Span, top: AbsRow) -> bool {
    let off = if heads_itself(span) {
        header_top(span) < top
    } else {
        span.prompt_start < top && span.header_end() <= top
    };
    !span.at_prompt() && off && span.end.is_none_or(|end| top < end)
}

impl TerminalState {
    /// The header to pin along the pane's top edge, with the view
    /// scrolled `offset` rows into history.
    pub(super) fn sticky_header(&self, offset: usize) -> Option<StickyHeader> {
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let mut entries = self
            .tracker
            .entries()
            .skip_while(|entry| !sticks_at(&entry.span, top));
        let entry = entries.next()?;
        let span = entry.span;
        let command = self.header_command(&span, history)?;
        let heading = heads_itself(&span).then(|| heading(entry, 0));
        // How near under the top the next block's header is.
        let next = heading.as_ref().and_then(|_| entries.next());
        let lift = match next.map(|next| header_top(&next.span) - top) {
            Some(near) if near <= 0 => {
                log::error!(
                    "the next block's header is at {near} from the top, inside the one stuck there"
                );
                return None;
            }
            Some(near) => num::usize_from_i64((HEADED_ROWS - near).max(0)),
            None => 0,
        };
        Some(StickyHeader {
            command,
            failed: span.exit_code.is_some_and(|code| code != 0),
            running: !span.is_closed(),
            dots: self.dots_on(&span),
            heading,
            lift,
        })
    }

    /// The command of `span`'s header, as its rows show it, the rows
    /// joined; `None` when it is blank or its rows have left history.
    fn header_command(&self, span: &Span, history: usize) -> Option<String> {
        let (echo_row, echo_col) = span.prompt_end?;
        let mut command = String::new();
        for r in echo_row..span.header_end() {
            let line = self.tracker.line(history, r);
            if line < -(num::i64_from_usize(history)) {
                return None; // header rows already pruned from scrollback
            }
            // The grid has no row under the screen; asking it for
            // one would end the program.
            let Some(grid_row) = self.grid_row(line) else {
                log::error!("a block header's row {r} is below the screen; no sticky header");
                return None;
            };
            let from = if r == echo_row { echo_col } else { 0 };
            command.push_str(&self.copied_cells(grid_row, from));
        }
        let command = command.trim().to_string();
        (!command.is_empty()).then_some(command)
    }
}
