//! The header that sticks to the top of the view (#28): the header of
//! the block the view's top row is in, once it is scrolled off above.
//! A block Flux heads sticks as it shows: its own header rows, its
//! heading over its command, are put over the top rows of the view,
//! where they are drawn as they are in the block; the next block's
//! header, coming up under it, pushes them out a row at a time.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Column;
use flux_types::{Gap, Heading, StickyHeader, TerminalGrid, num};

use super::heading::heading;
use crate::spans::{AbsRow, Span};
use crate::state::TerminalState;

/// The rows a header Flux heads sticks with: its heading and its
/// command.
const HEADED_ROWS: AbsRow = 2;

/// Whether `span`'s header sticks with the view's top at absolute row
/// `top`: the top is in the block, under the header's first row (all
/// of the header, when the shell drew a prompt).
fn sticks_at(span: &Span, top: AbsRow) -> bool {
    let off = if span.heads_itself() {
        span.header_top() < top
    } else {
        span.prompt_start < top && span.header_end() <= top
    };
    !span.at_prompt() && off && span.end.is_none_or(|end| top < end)
}

impl TerminalState {
    /// Pin the header of the block at the top of `grid`, the view
    /// scrolled `offset` rows into history, and say so in it. A block
    /// Flux heads has its header rows put over the view's top rows.
    pub(super) fn pin_sticky_header(&self, grid: &mut TerminalGrid, offset: usize) {
        let Some((sticky, span)) = self.stuck_block(offset, grid.gap) else {
            return;
        };
        if sticky.heading.is_some() {
            self.pin_header_rows(grid, &span, &sticky);
        }
        grid.sticky_header = Some(sticky);
    }

    /// Put `span`'s header rows that `sticky` shows over the top rows
    /// of `grid`, as the block shows them: copied, then decorated as
    /// its header is in view, its heading on the first when it is
    /// there. The headings and links of the rows they cover go.
    fn pin_header_rows(&self, grid: &mut TerminalGrid, span: &Span, sticky: &StickyHeader) {
        let rows = sticky.rows();
        let from = span.header_top() + num::i64_from_usize(sticky.lift);
        let history = self.term.grid().history_size();
        for row in 0..rows {
            let abs = from + num::i64_from_usize(row);
            let Some(cells) = self.grid_row(self.tracker.line(history, abs)) else {
                log::error!("a pinned header's row {abs} has left the grid; it is not pinned");
                return;
            };
            for col in 0..self.cols {
                self.show_cell(grid, (row, col), &cells[Column(col)], false);
            }
        }
        let shown_to = span.header_end().min(from + num::i64_from_usize(rows));
        self.decorate_header(grid, span, from, shown_to);
        grid.headings.retain(|heading| heading.row >= rows);
        if let Some(heading) = sticky.heading.as_ref().filter(|_| sticky.lift == 0) {
            grid.headings.insert(
                0,
                Heading {
                    row: 0,
                    ..heading.clone()
                },
            );
        }
        grid.links
            .retain(|link| link.cells.iter().all(|&(row, _)| row >= rows));
    }

    /// The header to pin along the pane's top edge, with the view
    /// scrolled `offset` rows into history.
    #[cfg(test)]
    pub(super) fn sticky_header(&self, offset: usize) -> Option<StickyHeader> {
        let gap = self.plan_view().gap(offset);
        self.stuck_block(offset, gap).map(|(sticky, _)| sticky)
    }

    /// The header to pin along the pane's top edge, with the view
    /// scrolled `offset` rows into history and its band `gap`, and its
    /// block's span.
    fn stuck_block(&self, offset: usize, gap: Gap) -> Option<(StickyHeader, Span)> {
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let mut entries = self
            .tracker
            .entries()
            .skip_while(|entry| !sticks_at(&entry.span, top));
        let entry = entries.next()?;
        let span = entry.span;
        let command = self.header_command(&span, history)?;
        let heading = span.heads_itself().then(|| heading(entry, 0));
        // How near under the top the next block's header is, or the
        // band, which pushes the pinned rows out the same way: they
        // are never cut in two by it.
        let next = heading.as_ref().and_then(|_| entries.next());
        let band = heading
            .as_ref()
            .and_then(|_| gap.rows_over())
            .map(num::i64_from_usize);
        let near = [next.map(|next| next.span.header_top() - top), band]
            .into_iter()
            .flatten()
            .min();
        let lift = match near {
            Some(near) if near <= 0 => {
                log::error!(
                    "the next block's header is at {near} from the top, inside the one stuck there"
                );
                return None;
            }
            Some(near) => num::usize_from_i64((HEADED_ROWS - near).max(0)),
            None => 0,
        };
        let sticky = StickyHeader {
            command,
            failed: span.exit_code.is_some_and(|code| code != 0),
            running: !span.is_closed(),
            dots: self.dots_on(&span),
            heading,
            lift,
        };
        Some((sticky, span))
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
