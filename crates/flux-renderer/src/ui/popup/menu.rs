//! The completion menu itself: how a row's width is shared out, where
//! the card goes, and its rows.

use crate::atlas::{UiLine, UiWeight};
use crate::ui::completion::{CompletionMenu, MenuSide, PopupKind};
use crate::ui::kit::{Band, Canvas, ListRow, cut_to_cells, measure};
use flux_types::{Color, Rect, UiColors, num};

/// How a row's width is shared out.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MenuColumns {
    /// Cells of a name shown; a longer name is cut.
    name_cells: usize,
    /// Whether the kind is written after the name.
    label: bool,
    /// The whole card's width in pixels.
    width: f32,
}

/// What a row's width is made of, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowWidths {
    /// What a row needs besides its name and label: padding, icon,
    /// gaps.
    fixed: f32,
    /// The widest label, with the gap before it.
    label: f32,
    /// One cell of a name.
    cell: f32,
}

/// Share out a row. `longest` is the longest name in cells, `least`
/// the narrowest the card is drawn and `most` the widest it may be
/// (its pane, less a margin).
///
/// The name gives way first, down to [`measure::MENU_LEAST_NAME`]
/// cells; then the label goes; then the name gives way again. `None`
/// when not even one cell of a name fits: nothing is drawn rather
/// than spill onto the pane next door.
fn menu_columns(longest: usize, row: RowWidths, least: f32, most: f32) -> Option<MenuColumns> {
    let RowWidths {
        fixed,
        label,
        cell: cell_w,
    } = row;
    if cell_w.is_nan() || cell_w <= 0.0 {
        return None;
    }
    let longest = longest.clamp(1, measure::MENU_MOST_NAME);
    let cells = |pixels: f32| num::usize_from_f32((pixels.max(0.0) / cell_w).floor());
    let with_label = cells(most - fixed - label);
    let (name_cells, label_shown) = if with_label >= longest.min(measure::MENU_LEAST_NAME) {
        (with_label.min(longest), true)
    } else {
        (cells(most - fixed).min(longest), false)
    };
    if name_cells == 0 {
        return None;
    }
    let width =
        fixed + num::f32_from_usize(name_cells) * cell_w + if label_shown { label } else { 0.0 };
    Some(MenuColumns {
        name_cells,
        label: label_shown,
        width: width.max(least).min(most).round(),
    })
}

/// The card's left edge: at the cursor, slid left if it would run
/// past its pane's right edge, but never left of the pane.
fn menu_left(cursor_x: f32, width: f32, pane_x: f32, pane_w: f32, margin: f32) -> f32 {
    cursor_x
        .min(pane_x + pane_w - margin - width)
        .max(pane_x + margin)
        .round()
}

/// The card's top edge: just clear of the cursor's row (whose top is
/// `row_y`) on the side asked for. Above, it is not pushed off the
/// top of the window.
fn menu_top(side: MenuSide, row_y: f32, cell_h: f32, height: f32, margin: f32) -> f32 {
    match side {
        MenuSide::Above => (row_y - margin - height).max(margin),
        MenuSide::Below => row_y + cell_h + margin,
    }
    .round()
}

/// Each row's kind in words, shaped at `size`; and after it, for a
/// menu of one row out of many, how far down the list it is
/// (`in_row`).
fn row_labels(
    canvas: &mut Canvas<'_>,
    asked: &CompletionMenu<'_>,
    in_row: Option<(usize, usize)>,
    size: f32,
) -> Vec<UiLine> {
    asked
        .candidates
        .iter()
        .map(|(_, kind)| {
            let label = match in_row {
                Some((at, of)) => format!("{} · {at} of {of}", kind.label()),
                None => kind.label().to_string(),
            };
            canvas.text(&label, size, UiWeight::Regular, f32::MAX)
        })
        .collect()
}

/// The line under the rows of a list longer than the menu: the lit
/// entry's place and how many there are ("14 of 30"), in no more
/// than `room` pixels.
fn count_line(
    canvas: &mut Canvas<'_>,
    count: Option<(usize, usize)>,
    size: f32,
    room: f32,
) -> Option<UiLine> {
    let (at, of) = count?;
    Some(canvas.text(&format!("{at} of {of}"), size, UiWeight::Regular, room))
}

/// The menu, placed: its card, how a row's width is shared out, and
/// the sizes it is drawn at, in pixels.
pub(super) struct Menu {
    pub(super) rect: Rect,
    /// The side of the cursor's row it stands on.
    pub(super) side: MenuSide,
    /// The top and bottom its card stays between.
    pub(super) band: (f32, f32),
    columns: MenuColumns,
    /// One cell of a name, in the code face it is drawn in.
    name_cell: f32,
    /// The space inside the card's edge, and inside each end of a row.
    pub(super) pad: f32,
    row_pad: f32,
    pub(super) row_h: f32,
    icon: f32,
    icon_gap: f32,
    label_gap: f32,
    /// How near the card comes to its pane's edges.
    pub(super) margin: f32,
    /// The size of a row's kind in words.
    label_size: f32,
    /// Each row's kind in words, shaped.
    labels: Vec<UiLine>,
    /// How far down a longer list the rows are ("14 of 30"), shaped:
    /// a line under the rows, as tall as one.
    count: Option<UiLine>,
}

impl Menu {
    /// Lay out the menu `asked` for. `None` where its pane has
    /// no room for even one cell of a name.
    pub(super) fn place(
        canvas: &mut Canvas<'_>,
        asked: &CompletionMenu<'_>,
        row_h: f32,
    ) -> Option<Self> {
        // A name is measured in cells of the code face it is drawn
        // in; the menu is placed by the terminal's, as the cursor is.
        let label_size = canvas.pt(measure::LABEL_PT);
        let (name_cell, _) = canvas.code_cell(label_size);
        let (cell_w, cell_h) = canvas.cell();
        let pad = canvas.px(measure::MENU_PAD);
        let row_pad = canvas.px(measure::MENU_ROW_PAD);
        let icon = canvas.px(measure::MENU_ICON);
        let icon_gap = canvas.px(measure::HISTORY_ICON_GAP);
        let label_gap = canvas.px(measure::MENU_LABEL_GAP);
        let margin = canvas.px(measure::MENU_MARGIN);
        // A menu of one row has no room for a line under it: what
        // it would say there goes after the row's kind.
        let in_row = asked.count.filter(|_| asked.candidates.len() == 1);
        let labels = row_labels(canvas, asked, in_row, label_size);
        let label_w = labels.iter().map(|line| line.width).fold(0.0, f32::max);
        let longest = asked
            .candidates
            .iter()
            .map(|(name, _)| name.chars().count())
            .max()
            .unwrap_or(0);
        let row = RowWidths {
            fixed: (pad + row_pad) * 2.0 + icon + icon_gap,
            label: label_gap + label_w,
            cell: name_cell,
        };
        let least = canvas.pt(measure::MENU_LEAST);
        let columns = menu_columns(longest, row, least, asked.pane_w - margin * 2.0)?;
        let count_room = columns.width - (pad + row_pad) * 2.0;
        let under = asked.count.filter(|_| in_row.is_none());
        let count = count_line(canvas, under, label_size, count_room);
        let lines = asked.candidates.len() + usize::from(count.is_some());
        let height = pad * 2.0 + row_h * num::f32_from_usize(lines);
        let left = menu_left(
            asked.pane_x + num::f32_from_usize(asked.col) * cell_w,
            columns.width,
            asked.pane_x,
            asked.pane_w,
            margin,
        );
        // It stands just clear of the cursor's row, and is not
        // pushed off the top of the window.
        let top = menu_top(asked.side, asked.row_y, cell_h, height, margin);
        Some(Self {
            rect: Rect::new(left, top, columns.width, height),
            side: asked.side,
            band: asked.band,
            columns,
            name_cell,
            pad,
            row_pad,
            row_h,
            icon,
            icon_gap,
            label_gap,
            margin,
            label_size,
            labels,
            count,
        })
    }

    /// The top of the first row.
    pub(super) fn rows_top(&self) -> f32 {
        self.rect.y + self.pad
    }

    /// The box the rows fill, the height of each, and how many.
    pub(super) fn rows(&self) -> (Rect, f32, usize) {
        let count = self.labels.len();
        let rows = Rect::new(
            self.rect.x,
            self.rows_top(),
            self.columns.width,
            self.row_h * num::f32_from_usize(count),
        );
        (rows, self.row_h, count)
    }

    /// Draw the card, every row (`selected` is the lit one), and
    /// under them the count, if the list is longer than the rows.
    pub(super) fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        candidates: &[(String, PopupKind)],
        selected: usize,
    ) {
        canvas.panel(self.rect);
        for (index, ((name, kind), label)) in candidates.iter().zip(&self.labels).enumerate() {
            let entry = Entry {
                index,
                name,
                kind: *kind,
                lit: index == selected,
            };
            self.draw_row(canvas, &entry, label);
        }
        if let Some(count) = &self.count {
            let band = Band::new(
                self.rows_top() + num::f32_from_usize(candidates.len()) * self.row_h,
                self.row_h,
            );
            canvas.draw(
                count,
                self.rect.x + self.pad + self.row_pad,
                band.text_top(self.label_size),
                canvas.ui.input_dim,
            );
        }
    }

    /// One row: its icon, as much of its name as it has cells for,
    /// and its kind in words where that is shown.
    fn draw_row(&self, canvas: &mut Canvas<'_>, entry: &Entry<'_>, label: &UiLine) {
        let left = self.rect.x;
        let band = Band::new(
            self.rows_top() + num::f32_from_usize(entry.index) * self.row_h,
            self.row_h,
        );
        let (text, dim) = row_colors(canvas.ui, entry.kind, entry.lit);
        let x = left + self.pad + self.row_pad;
        let name_x = x + self.icon + self.icon_gap;
        let mark = Rect::new(
            left + self.pad,
            band.top,
            self.columns.width - self.pad * 2.0,
            self.row_h,
        );
        canvas.list_row(
            band,
            &ListRow {
                mark: entry.lit.then_some(mark),
                icon: entry.kind.icon(),
                icon_x: x,
                icon_size: self.icon,
                icon_color: text,
                text: &cut_to_cells(entry.name, self.columns.name_cells),
                text_x: name_x,
                text_color: text,
            },
        );
        if self.columns.label {
            let shown = entry.name.chars().count().min(self.columns.name_cells);
            canvas.draw(
                label,
                name_x + num::f32_from_usize(shown) * self.name_cell + self.label_gap,
                band.text_top(self.label_size),
                dim,
            );
        }
    }
}

/// One candidate of the menu, and where it is in the list.
struct Entry<'t> {
    index: usize,
    name: &'t str,
    kind: PopupKind,
    lit: bool,
}

/// The colors of a row's name and of its kind in words. On the lit
/// row everything is in the one color made to be read on it.
const fn row_colors(ui: &UiColors, kind: PopupKind, lit: bool) -> (Color, Color) {
    if lit {
        return (ui.popup_selected_text, ui.popup_selected_text);
    }
    match kind {
        PopupKind::Directory => (ui.popup_directory, ui.input_dim),
        PopupKind::Symlink => (ui.popup_symlink, ui.input_dim),
        PopupKind::File | PopupKind::Other | PopupKind::Branch => (ui.popup_file, ui.input_dim),
        PopupKind::CurrentBranch => (ui.accent, ui.input_dim),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::Icon;

    const CELL: f32 = 10.0;
    const FIXED: f32 = 60.0;
    const LABEL: f32 = 80.0;
    const ROW: RowWidths = RowWidths {
        fixed: FIXED,
        label: LABEL,
        cell: CELL,
    };

    fn columns(longest: usize, most: f32) -> Option<MenuColumns> {
        menu_columns(longest, ROW, 120.0, most)
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn the_menu_is_as_wide_as_its_longest_name_and_label() {
        let fits = columns(12, 1000.0).unwrap();
        assert_eq!((fits.name_cells, fits.label), (12, true));
        assert_eq!(fits.width, FIXED + 120.0 + LABEL);
        // Short lists keep a least width.
        assert_eq!(columns(1, 1000.0).unwrap().width, FIXED + 10.0 + LABEL);
        assert_eq!(
            menu_columns(
                1,
                RowWidths {
                    fixed: 10.0,
                    label: 0.0,
                    ..ROW
                },
                120.0,
                1000.0
            )
            .unwrap()
            .width,
            120.0
        );
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn a_long_name_gives_way_and_the_label_stays() {
        let cut = columns(40, FIXED + LABEL + 200.0).unwrap();
        assert_eq!((cut.name_cells, cut.label), (20, true));
        assert_eq!(cut.width, FIXED + LABEL + 200.0);
        // No name is given more than the most.
        let long = columns(500, 100_000.0).unwrap();
        assert_eq!(long.name_cells, measure::MENU_MOST_NAME);
    }

    #[test]
    fn a_narrow_pane_loses_the_label_then_the_name_then_the_menu() {
        let least = num::f32_from_usize(measure::MENU_LEAST_NAME) * CELL;
        // Room for the least of a name beside the label: both.
        assert!(columns(40, FIXED + LABEL + least).unwrap().label);
        // A pixel less: the label goes and the name has its room.
        let bare = columns(40, FIXED + LABEL + least - 1.0).unwrap();
        assert!(!bare.label);
        assert_eq!(bare.name_cells, measure::MENU_LEAST_NAME + 7);
        // A short name needs less to keep its label.
        assert!(columns(3, FIXED + LABEL + 30.0).unwrap().label);
        // Never wider than its pane.
        for most in [70.0, 100.0, 250.0, 400.0] {
            let got = columns(40, most).unwrap();
            assert!(got.width <= most, "{got:?} in {most}");
        }
        // Not one cell of a name: nothing.
        assert_eq!(columns(40, FIXED + 9.0), None);
        assert_eq!(
            menu_columns(40, RowWidths { cell: 0.0, ..ROW }, 120.0, 500.0),
            None
        );
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn the_menu_starts_at_the_cursor_and_stays_in_its_pane() {
        // Pane from 100 to 700, a margin of 4.
        assert_eq!(menu_left(300.0, 200.0, 100.0, 600.0, 4.0), 300.0);
        assert_eq!(
            menu_left(650.0, 200.0, 100.0, 600.0, 4.0),
            496.0,
            "slid left"
        );
        assert_eq!(menu_left(50.0, 200.0, 100.0, 600.0, 4.0), 104.0);
        // Wider than its pane's room: at the pane's left, not left of it.
        assert_eq!(menu_left(300.0, 900.0, 100.0, 600.0, 4.0), 104.0);
    }

    /// Compared as whole pixels: a top is rounded to one.
    #[test]
    fn the_menu_stands_clear_of_the_cursor_s_row_on_the_side_asked() {
        // The cursor's row from 300 to 320, a menu 100 tall, a
        // margin of 4.
        let top = |side, row_y| num::usize_from_f32(menu_top(side, row_y, 20.0, 100.0, 4.0));
        assert_eq!(top(MenuSide::Above, 300.0), 196, "ends 4 above the row");
        assert_eq!(top(MenuSide::Below, 300.0), 324, "starts 4 below it");
        // Above with too little room: at the top, not off it.
        assert_eq!(top(MenuSide::Above, 60.0), 4);
        assert_eq!(top(MenuSide::Below, 0.0), 24);
    }

    #[test]
    fn a_name_is_cut_with_a_mark() {
        assert_eq!(cut_to_cells("src", 8), "src");
        assert_eq!(cut_to_cells("resources/", 10), "resources/");
        assert_eq!(cut_to_cells("resources/", 6), "resou…");
        assert_eq!(cut_to_cells("resources/", 1), "…");
        assert_eq!(cut_to_cells("resources/", 0), "");
    }

    #[test]
    fn each_kind_has_its_label_and_an_icon() {
        let kinds = [
            PopupKind::Directory,
            PopupKind::File,
            PopupKind::Symlink,
            PopupKind::Other,
            PopupKind::Branch,
            PopupKind::CurrentBranch,
        ];
        let labels: std::collections::HashSet<_> = kinds.iter().map(|k| k.label()).collect();
        assert_eq!(labels.len(), kinds.len());
        assert_eq!(PopupKind::Directory.icon(), Icon::Folder);
        assert_eq!(PopupKind::File.icon(), Icon::File);
        assert_eq!(PopupKind::Branch.icon(), Icon::GitBranch);
        assert_eq!(PopupKind::CurrentBranch.icon(), Icon::GitBranch);
    }
}
