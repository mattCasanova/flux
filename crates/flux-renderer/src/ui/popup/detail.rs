//! The card beside the completion menu, which says more about the
//! row stood on: where it goes and what is on it.

use super::menu::Menu;
use crate::atlas::{UiWeight, ui_line_height};
use crate::ui::completion::{MenuDetail, MenuSide};
use crate::ui::kit::{Band, Canvas, Span, cut_to_cells, measure};
use flux_types::{Rect, num};

/// `path` on lines of at most `cells` characters, at most `lines`
/// of them. A line ends after a `/` where it can, so a name is not
/// split; the last line is cut with a mark if there is more.
fn wrapped(path: &str, cells: usize, lines: usize) -> Vec<String> {
    if cells == 0 || lines == 0 {
        return Vec::new();
    }
    let mut rest: Vec<char> = path.chars().collect();
    let mut out = Vec::new();
    while !rest.is_empty() {
        if out.len() + 1 == lines || rest.len() <= cells {
            out.push(cut_to_cells(&rest.iter().collect::<String>(), cells));
            break;
        }
        let end = rest
            .iter()
            .take(cells)
            .rposition(|c| *c == '/')
            .map_or(cells, |slash| slash + 1);
        out.push(rest.drain(..end).collect());
    }
    out
}

/// The detail card's left edge and width: right of the menu, or
/// left of it if that side has more room. It is `wanted` wide where
/// there is room for that, narrower where there is not, and not
/// shown (`None`) where neither side has room for `least`.
///
/// `bounds` is what it must stay between: from the menu's pane on
/// the left (beyond it may be the sidebar, which is drawn over it)
/// to the window's edge on the right.
fn detail_side(menu: Rect, wanted: f32, least: f32, bounds: Span, gap: f32) -> Option<(f32, f32)> {
    let right = bounds.to - gap - (menu.x + menu.width + gap);
    let left = menu.x - gap - (bounds.from + gap);
    if right >= wanted || right >= left {
        let width = right.min(wanted);
        (width >= least).then(|| ((menu.x + menu.width + gap).round(), width.round()))
    } else {
        let width = left.min(wanted);
        (width >= least).then(|| ((menu.x - gap - width).round(), width.round()))
    }
}

/// The detail card's top beside a menu above the cursor's row:
/// level with the row stood on, but ending no lower than the menu
/// does (`menu_bottom`: under that is the line being typed). `None`
/// when that would start it above `least`, the top it must stay
/// under: a card with no room over the line is not drawn.
fn detail_top(row_y: f32, height: f32, menu_bottom: f32, least: f32) -> Option<f32> {
    let top = row_y.min(menu_bottom - height).round();
    (top >= least).then_some(top)
}

/// The card beside the menu, placed: where it is, and what its
/// lines are.
pub(super) struct DetailCard {
    pub(super) rect: Rect,
    /// The space inside its edge.
    pad: f32,
    /// The path, on the lines it is wrapped onto.
    path: Vec<String>,
    /// The gap between the path and the facts under it.
    gap: f32,
    /// The height of a fact's row, and the cells a line has.
    fact_row: f32,
    cells: usize,
}

impl DetailCard {
    /// Lay the card out beside `menu`, level with the row at
    /// `lit_row`, between the pane's left edge and the window's right
    /// (`bounds`). `None` where there is nothing to say, or no side
    /// has room for it.
    pub(super) fn place(
        canvas: &mut Canvas<'_>,
        detail: &MenuDetail,
        menu: &Menu,
        lit_row: usize,
        bounds: Span,
    ) -> Option<Self> {
        if detail.path.is_empty() && detail.facts.is_empty() && detail.mode.is_none() {
            return None;
        }
        let (cell_w, line_h) = canvas.code_cell(canvas.pt(measure::LABEL_PT));
        let edge = menu.margin + menu.pad;
        let (card_x, width) = detail_side(
            menu.rect,
            canvas.px(measure::MENU_DETAIL_WIDTH),
            canvas.px(measure::MENU_DETAIL_LEAST),
            bounds,
            edge,
        )?;
        let pad = canvas.px(measure::CARD_PAD);
        let fact_row = canvas.px(measure::CARD_ROW);
        let cells = num::usize_from_f32(((width - pad * 2.0).max(0.0) / cell_w).floor());
        let path = wrapped(&detail.path, cells, measure::MENU_DETAIL_PATH_LINES);
        let path_h = line_h * num::f32_from_usize(path.len());
        let gap = if path.is_empty() || (detail.facts.is_empty() && detail.mode.is_none()) {
            0.0
        } else {
            (canvas.px(measure::CARD_GAP) * 0.5).round()
        };
        let fact_rows = detail.facts.len() + usize::from(detail.mode.is_some());
        let height = pad * 2.0 + path_h + gap + fact_row * num::f32_from_usize(fact_rows);
        let row_y = menu.rows_top() + num::f32_from_usize(lit_row) * menu.row_h - menu.pad;
        let top = match menu.side {
            MenuSide::Above => {
                detail_top(row_y, height, menu.rect.y + menu.rect.height, menu.band.0)?
            }
            // Over a menu below the cursor's row is the line being
            // typed: the card starts where the menu does, whichever
            // row is stood on, and must end by the bottom it is
            // given.
            MenuSide::Below => Some(menu.rect.y).filter(|top| top + height <= menu.band.1)?,
        };
        Some(Self {
            rect: Rect::new(card_x, top, width, height),
            pad,
            path,
            gap,
            fact_row,
            cells,
        })
    }

    /// Draw the card: the path, the facts each on a line, and who
    /// may do what with it.
    pub(super) fn draw(&self, canvas: &mut Canvas<'_>, detail: &MenuDetail) {
        let ui = canvas.ui;
        let size = canvas.pt(measure::LABEL_PT);
        let small = canvas.pt(measure::DETAIL_PT);
        canvas.panel(self.rect);
        let x = self.rect.x + self.pad;
        let mut y = self.rect.y + self.pad;
        for line in &self.path {
            let shaped = canvas.code(line, size);
            canvas.draw(&shaped, x, y, ui.input_text);
            y += ui_line_height(size);
        }
        y += self.gap;
        for fact in &detail.facts {
            let room = self.rect.width - self.pad * 2.0;
            let line = canvas.text(fact, small, UiWeight::Regular, room);
            let band = Band::new(y, self.fact_row);
            canvas.draw(&line, x, band.text_top(small), ui.input_dim);
            y += self.fact_row;
        }
        if let Some(mode) = &detail.mode {
            let band = Band::new(y, self.fact_row);
            let mode = canvas.code(&cut_to_cells(mode, self.cells), small);
            canvas.draw(&mode, x, band.text_top(small), ui.input_dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_wrapped_onto_a_few_lines() {
        assert_eq!(wrapped("crates/flux", 20, 3), vec!["crates/flux"]);
        // A line ends after a slash where it can.
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 34, 3),
            vec!["crates/flux-terminal/src/state/", "search.rs"]
        );
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 26, 3),
            vec!["crates/flux-terminal/src/", "state/search.rs"]
        );
        // A name longer than a line is split where the line ends.
        assert_eq!(
            wrapped("a-very-long-name-with-no-slash.txt", 16, 3),
            vec!["a-very-long-name", "-with-no-slash.t", "xt"]
        );
        // Out of lines: the last is cut with a mark.
        assert_eq!(
            wrapped("crates/flux-terminal/src/state/search.rs", 10, 2),
            vec!["crates/", "flux-term…"]
        );
        assert!(wrapped("abc", 0, 3).is_empty());
        assert!(wrapped("", 10, 3).is_empty());
    }

    #[test]
    fn the_detail_card_goes_where_there_is_room() {
        let menu = Rect::new(200.0, 300.0, 250.0, 120.0);
        // Right of the menu, as wide as wanted.
        assert_eq!(
            detail_side(menu, 300.0, 150.0, Span::new(0.0, 1000.0), 8.0),
            Some((458.0, 300.0))
        );
        // Less room than wanted: narrower, still on the right.
        assert_eq!(
            detail_side(menu, 300.0, 150.0, Span::new(0.0, 700.0), 8.0),
            Some((458.0, 234.0))
        );
        // More room on the left: there, against the menu.
        let far = Rect::new(600.0, 300.0, 250.0, 120.0);
        assert_eq!(
            detail_side(far, 300.0, 150.0, Span::new(0.0, 1000.0), 8.0),
            Some((292.0, 300.0))
        );
        // The left room ends at the pane's edge (a sidebar is beyond
        // it): the card is cut to what is there, or not shown.
        assert_eq!(
            detail_side(far, 300.0, 150.0, Span::new(400.0, 1000.0), 8.0),
            Some((408.0, 184.0))
        );
        assert_eq!(
            detail_side(far, 300.0, 150.0, Span::new(460.0, 1000.0), 8.0),
            None
        );
        // Neither side has the least: none.
        let wide = Rect::new(100.0, 300.0, 800.0, 120.0);
        assert_eq!(
            detail_side(wide, 300.0, 150.0, Span::new(0.0, 1000.0), 8.0),
            None
        );

        // Level with its row; ending no lower than the menu; and
        // not drawn where that would start it above the top it has.
        assert_eq!(detail_top(330.0, 80.0, 600.0, 8.0), Some(330.0));
        assert_eq!(detail_top(590.0, 80.0, 600.0, 8.0), Some(520.0));
        assert_eq!(detail_top(8.0, 80.0, 600.0, 8.0), Some(8.0));
        assert_eq!(detail_top(7.0, 80.0, 600.0, 8.0), None);
        assert_eq!(detail_top(50.0, 80.0, 60.0, 8.0), None);
        assert_eq!(detail_top(50.0, 80.0, 60.0, -20.0), Some(-20.0));
    }
}
