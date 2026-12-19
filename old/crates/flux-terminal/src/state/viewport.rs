//! Where the view sits in the scrollback, and the text the mouse
//! selects in it.

use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use flux_types::num;

use super::TerminalState;

/// How a mouse gesture groups cells.
///
/// Mapped onto alacritty's selection machinery (which anchors to
/// CONTENT in absolute scrollback coordinates, so selections survive
/// scrolling and can span far more than one screen).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SelectMode {
    /// Cell-by-cell (click + drag).
    Char,
    /// Word-snapped (double-click).
    Word,
    /// Whole lines (triple-click).
    Line,
    /// Rectangular (Alt+drag).
    Block,
}

impl SelectMode {
    const fn to_alacritty(self) -> SelectionType {
        match self {
            Self::Char => SelectionType::Simple,
            Self::Word => SelectionType::Semantic,
            Self::Line => SelectionType::Lines,
            Self::Block => SelectionType::Block,
        }
    }
}

impl TerminalState {
    /// Scroll the display by `lines` (positive = up into history,
    /// negative = down towards the live tail). Overshooting either end
    /// is a no-op.
    pub fn scroll_lines(&mut self, lines: i32) {
        self.scroll_view(Scroll::Delta(lines));
    }

    /// Scroll one screen up into history.
    pub fn scroll_page_up(&mut self) {
        self.scroll_view(Scroll::PageUp);
    }

    /// Scroll one screen down, toward the live tail.
    pub fn scroll_page_down(&mut self) {
        self.scroll_view(Scroll::PageDown);
    }

    /// Scroll back down to the live tail.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll_view(Scroll::Bottom);
    }

    /// The one road a scroll takes: no further up than the view can
    /// go, which is short of the history's top when the tail shows
    /// some of it already.
    pub(super) fn scroll_view(&mut self, scroll: Scroll) {
        self.term.scroll_display(scroll);
        self.keep_in_reach();
    }

    /// Current history offset in lines. 0 = tailing live output;
    /// positive = the user has scrolled that many lines into history.
    /// When new output arrives while scrolled up, alacritty grows the
    /// offset internally so the viewport doesn't jump — no gate needed
    /// on our side.
    #[must_use]
    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// Convert a viewport cell to alacritty grid coordinates (absolute
    /// within the visible+history window): grid line = viewport row −
    /// (display offset + the hidden-prompt bump the last snapshot
    /// applied, so clicks land on what was actually painted).
    fn viewport_to_point(&self, col: usize, row: usize) -> Point {
        let offset = self.display_offset() + self.view_bump;
        let line = Line(num::i32_from_usize(row) - num::i32_from_usize(offset));
        Point::new(line, Column(col.min(self.cols.saturating_sub(1))))
    }

    /// Begin a selection at a viewport cell. `right_side` picks the
    /// half of the cell the pointer landed in (char-precise edges).
    pub fn start_selection(&mut self, mode: SelectMode, col: usize, row: usize, right_side: bool) {
        let point = self.viewport_to_point(col, row);
        let side = if right_side { Side::Right } else { Side::Left };
        self.term.selection = Some(Selection::new(mode.to_alacritty(), point, side));
    }

    /// Extend the active selection to a viewport cell (drag /
    /// Shift+click).
    pub fn update_selection(&mut self, col: usize, row: usize, right_side: bool) {
        let point = self.viewport_to_point(col, row);
        let side = if right_side { Side::Right } else { Side::Left };
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    /// Drop the text selection, if there is one.
    pub const fn clear_terminal_selection(&mut self) {
        self.term.selection = None;
    }

    /// Whether there is a text selection, even an empty one (a
    /// click that never dragged).
    #[must_use]
    pub const fn has_selection(&self) -> bool {
        self.term.selection.is_some()
    }

    /// The selected text, across scrollback if the selection spans it.
    /// None when there's no selection or it's empty (a click that
    /// never dragged).
    #[must_use]
    pub fn selection_text(&self) -> Option<String> {
        self.term.selection_to_string().filter(|s| !s.is_empty())
    }
}
