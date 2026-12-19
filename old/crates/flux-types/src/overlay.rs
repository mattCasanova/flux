//! One modal box drawn over the window: the shortcut sheet, the
//! command palette, or a menu let down from a point. The app decides
//! the content. The renderer places it and paints it.

/// What to show. Rows are counted across sections for `selected`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayPanel {
    /// The panel's title line.
    pub title: String,
    /// The text typed so far. `Some` draws a search line with a cursor
    /// and pins the panel near the top so results growing or
    /// shrinking do not move it.
    pub query: Option<String>,
    /// The rows, in groups, in the order they flow into the columns.
    pub sections: Vec<OverlaySection>,
    /// Highlighted row, counted across all sections.
    pub selected: Option<usize>,
    /// Columns the sections flow into (at least 1).
    pub columns: usize,
    /// Dim line along the bottom: how to use or leave the panel.
    pub footer: String,
    /// Least width of one column, in cells. The palette sets it to
    /// fit its widest possible row, so the box keeps one width while
    /// the results change under it. 0 = size to the content.
    pub min_column_cells: usize,
    /// Leave the window behind the panel undimmed: for a panel whose
    /// choices show in that window as they are highlighted.
    pub clear_backdrop: bool,
    /// Let the panel down from this point, in pixels, as a menu: its
    /// top left corner there, moved left and up as far as it must to
    /// stay in the window; no title line; no wider than its rows (or
    /// `min_column_cells`); one column, whatever the window's height.
    pub menu_at: Option<(u32, u32)>,
}

impl OverlayPanel {
    /// Its rows are there to be picked, so the one under the pointer
    /// is marked: a palette's (under a search line) or a menu's. A
    /// sheet's rows are for reading.
    #[must_use]
    pub const fn picks(&self) -> bool {
        self.query.is_some() || self.menu_at.is_some()
    }
}

/// A group of rows, under a heading if it has one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlaySection {
    /// The line over the rows. `None` draws none and takes no line.
    pub heading: Option<String>,
    /// The rows, top to bottom.
    pub rows: Vec<OverlayRow>,
}

/// One line: what it is on the left, its shortcut on the right.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayRow {
    /// What the row is, on the left.
    pub label: String,
    /// The text on the right, most often the row's shortcut. Empty for none.
    pub hint: String,
}

/// What of the overlay a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayHit {
    /// No overlay there: the dimmed window, or no overlay at all.
    Outside,
    /// The panel, but no row of it.
    Panel,
    /// The row with this index, counted across sections as
    /// [`OverlayPanel::selected`] is.
    Row(usize),
}

#[cfg(test)]
mod tests {
    use super::OverlayPanel;

    /// A palette or a menu marks its rows. A sheet does not.
    #[test]
    fn a_palette_or_a_menu_marks_its_rows() {
        let sheet = OverlayPanel::default();
        assert!(!sheet.picks(), "a sheet is for reading");

        let palette = OverlayPanel {
            query: Some(String::new()),
            ..OverlayPanel::default()
        };
        assert!(palette.picks(), "a search line marks its rows");

        let menu = OverlayPanel {
            menu_at: Some((1, 2)),
            ..OverlayPanel::default()
        };
        assert!(menu.picks(), "a menu marks its rows");
    }
}
