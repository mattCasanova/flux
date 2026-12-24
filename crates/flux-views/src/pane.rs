use flux_cells::Cell as Written;
use flux_drawlist::{Cell as Drawn, CellGrid, CellRow, DrawList, Fill};
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect, Size};
use flux_paneframe::PaneFrame;

use crate::constants::{
    LEAST_GRID_COLUMNS, LEAST_GRID_ROWS, LEAST_PANE_COLUMNS, LEAST_PANE_ROWS, PANE_FLOOR_SLACK,
};
use crate::cursor::{DrawnCursor, DrawnIn};
use crate::hit::Hit;
use crate::look::{Look, Looks};
use crate::view::{Context, View};
use crate::wide::{in_view, shows_within};

// One pane's shell, as its frame says it is: the frame's rows as one
// grid of cells from the pane's top left, shown only inside the pane.
// Its bounds are the pane's place. The old Flux kept room round all
// its panes together (`[window]` padding) and none inside a pane, so
// there is no inset here.
//
// A frame scrolled between two rows has a part of its first row off
// its top: the grid then starts that part of a cell above the pane,
// in points, and is cut to the pane as ever, so a row slides in at
// the pane's foot as one slides out at its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PaneView<'a> {
    pub(crate) frame: &'a PaneFrame,
    // Whether a key typed now goes to this pane, of a window that
    // has the keyboard: its cursor is drawn by it.
    pub(crate) typed_at: bool,
}

// How many cells a pane in `place` holds: the whole pane's, as its
// shell is told the whole pane's rows (Matt, 2026-12-22). What a
// pane's shell is told and where its grid is drawn both come from
// the pane's place, here. Never less than one column and one row,
// in a place smaller than a cell too: a PTY told it has no rows or
// no columns hands the programs in it a screen none can draw on,
// and some divide by its width. The old Flux kept one of each.
pub(crate) fn grid_size(place: Rect, cell: CellSize) -> GridSize {
    let whole = cell.fit(place.size);
    GridSize {
        columns: whole.columns.max(LEAST_GRID_COLUMNS),
        rows: whole.rows.max(LEAST_GRID_ROWS),
    }
}

pub(crate) fn floor(cell: CellSize) -> Size {
    Size::new(
        (f32::from(LEAST_PANE_COLUMNS) + PANE_FLOOR_SLACK) * cell.width,
        (f32::from(LEAST_PANE_ROWS) + PANE_FLOOR_SLACK) * cell.height,
    )
}

impl PaneView<'_> {
    // No cell past the rows and columns the frame says are drawn
    // (`PaneFrame::drawn`), whatever rows it holds. The cursor is a
    // fill of the grid's, added after every row's own, so it is on
    // its cell's pixels and over what is behind that cell; a
    // character under a block is drawn in the color that shows on it.
    fn grid(self, bounds: Rect, context: Context<'_>) -> CellGrid {
        let size = self.frame.drawn();
        let looks = Looks::new(context);
        let font = context.terminal.font().size;
        let one_cell = context.text.cell(font);
        let cursor = DrawnCursor::of(
            self.frame,
            DrawnIn {
                cell: one_cell,
                settings: context.terminal.cursor(),
                typed_at: self.typed_at,
            },
        );
        let off_the_top = self.frame.scrolled_off().get() * one_cell.height;
        let mut grid = CellGrid {
            origin: Point::new(bounds.origin.x, bounds.origin.y - off_the_top),
            size: font,
            rows: Vec::new(),
            fills: Vec::new(),
        };
        for (row, line) in (0..size.rows).zip(self.frame.rows()) {
            let written = in_view(line, size.columns);
            let shown: Vec<Look> = (0..)
                .zip(written)
                .map(|(column, cell)| {
                    let look = looks.of(*cell);
                    if cursor
                        .as_ref()
                        .is_some_and(|cursor| cursor.covers(column, row))
                    {
                        looks.under_a_block(look)
                    } else {
                        look
                    }
                })
                .collect();
            let cells: Vec<Drawn> = (0..)
                .zip(written)
                .zip(&shown)
                .filter_map(|((column, cell), look)| {
                    let cell = drawn(column, *cell, *look)?;
                    Some(match shows_within(written, column) {
                        Some(columns) => cell.within(columns),
                        None => cell,
                    })
                })
                .collect();
            if !cells.is_empty() {
                grid.rows.push(CellRow { row, cells });
            }
            grid.fills.extend(fills(row, &shown));
        }
        grid.fills
            .extend(cursor.map(|cursor| cursor.fill(context.theme.ui.cursor)));
        grid
    }
}

fn drawn(column: u16, cell: Written, look: Look) -> Option<Drawn> {
    Some(Drawn {
        weight: look.weight,
        slant: look.slant,
        ..Drawn::new(column, cell.character(), look.text?)
    })
}

// A row's fills, from how its cells look, the first of them in
// column 0: one fill for each run of cells side by side with the
// same color behind them, and none where a cell stands on the
// pane's own. So a status line across the screen is one fill, and
// an empty row none. A cell joins the fill before it only where
// that fill ends at the cell and is its color.
fn fills(row: u16, looks: &[Look]) -> Vec<Fill> {
    let mut fills: Vec<Fill> = Vec::new();
    for (column, look) in (0..).zip(looks) {
        let Some(color) = look.background else {
            continue;
        };
        match fills.last_mut() {
            Some(run) if run.columns.end == column && run.color == color => {
                run.columns.end = column + 1;
            }
            _ => fills.push(Fill::new(row, column..column + 1, color)),
        }
    }
    fills
}

impl View for PaneView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let grid = self.grid(bounds, context);
        list.clip(bounds, |list| list.cell_grid(grid));
    }

    // The main area says which pane a point is in.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::Fill;
    use flux_font::{CellSize, Slant, Weight};
    use flux_math::{GridSize, Point, Rect, Size};

    use super::{fills, floor, grid_size};
    use crate::look::Look;

    const RED: Color = Color::from_rgb(200, 0, 0);
    const BLUE: Color = Color::from_rgb(0, 0, 200);

    fn on(background: Option<Color>) -> Look {
        Look {
            text: None,
            background,
            weight: Weight::Regular,
            slant: Slant::Upright,
        }
    }

    fn behind<const N: usize>(row: [Option<Color>; N]) -> [Look; N] {
        row.map(on)
    }

    #[test]
    fn a_row_with_nothing_behind_its_cells_has_no_fill() {
        assert_eq!(fills(3, &[]), []);
        assert_eq!(fills(3, &behind([None; 5])), []);
    }

    #[test]
    fn cells_side_by_side_with_one_color_behind_them_are_one_fill_in_their_row() {
        let bar = behind([Some(RED); 80]);
        assert_eq!(fills(23, &bar), [Fill::new(23, 0..80, RED)]);
        let part = behind([None, None, Some(RED), Some(RED), Some(RED), None]);
        assert_eq!(fills(0, &part), [Fill::new(0, 2..5, RED)]);
        let last = behind([None, Some(BLUE)]);
        assert_eq!(fills(7, &last), [Fill::new(7, 1..2, BLUE)]);
    }

    #[test]
    fn a_fill_ends_at_a_gap_or_at_another_color_and_the_next_begins_at_its_own_cell() {
        let (red, blue) = (Some(RED), Some(BLUE));
        let row = behind([red, red, None, red, blue, blue, None, None, blue, red]);
        assert_eq!(
            fills(1, &row),
            [
                Fill::new(1, 0..2, RED),
                Fill::new(1, 3..4, RED),
                Fill::new(1, 4..6, BLUE),
                Fill::new(1, 8..9, BLUE),
                Fill::new(1, 9..10, RED),
            ]
        );
    }

    // Only what is behind a cell says where a fill ends.
    #[test]
    fn cells_that_differ_in_their_text_alone_share_a_fill() {
        let row = [
            Look {
                text: Some(BLUE),
                weight: Weight::Bold,
                ..on(Some(RED))
            },
            on(Some(RED)),
            Look {
                slant: Slant::Italic,
                ..on(Some(RED))
            },
        ];
        assert_eq!(fills(0, &row), [Fill::new(0, 0..3, RED)]);
    }

    const CELL: CellSize = CellSize {
        width: 8.0,
        height: 16.0,
    };

    #[test]
    fn a_pane_holds_the_whole_cells_of_its_whole_place() {
        let place = Rect::new(230.0, 34.0, 647.0, 390.0);
        assert_eq!(
            grid_size(place, CELL),
            GridSize {
                columns: 80,
                rows: 24
            }
        );
    }

    #[test]
    fn a_place_smaller_than_a_cell_still_holds_one_column_and_one_row() {
        let one = GridSize {
            columns: 1,
            rows: 1,
        };
        for size in [
            Size::new(7.9, 15.9),
            Size::new(0.0, 0.0),
            Size::new(-14.0, -3.0),
        ] {
            let place = Rect {
                origin: Point::new(230.0, 34.0),
                size,
            };
            assert_eq!(grid_size(place, CELL), one, "{size:?}");
        }
        let narrow = Rect::new(0.0, 0.0, 5.0, 100.0);
        assert_eq!(
            grid_size(narrow, CELL),
            GridSize {
                columns: 1,
                rows: 6
            },
            "each way on its own"
        );
        let flat = Rect::new(0.0, 0.0, 100.0, 5.0);
        assert_eq!(
            grid_size(flat, CELL),
            GridSize {
                columns: 12,
                rows: 1
            }
        );
    }

    #[test]
    fn the_floor_is_twenty_columns_and_two_rows_and_half_a_cell_of_each() {
        assert_eq!(floor(CELL), Size::new(164.0, 40.0));
        let larger = CellSize {
            width: 10.0,
            height: 22.0,
        };
        assert_eq!(floor(larger), Size::new(205.0, 55.0));
    }

    // The reason for the slack: a pane at its floor holds its least
    // columns and rows however the division falls.
    #[test]
    fn a_pane_at_its_floor_holds_its_least_columns_and_rows() {
        for cell in [
            CELL,
            CellSize {
                width: 8.5,
                height: 17.0,
            },
            CellSize {
                width: 26.0 / 3.0,
                height: 50.0 / 3.0,
            },
        ] {
            let place = Rect {
                origin: Point::new(0.0, 0.0),
                size: floor(cell),
            };
            assert_eq!(
                grid_size(place, cell),
                GridSize {
                    columns: 20,
                    rows: 2
                },
                "{cell:?}"
            );
        }
    }
}
