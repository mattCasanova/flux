use flux_drawlist::{Cell, CellGrid, CellRow, DrawList};
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect, Size};
use flux_paneframe::PaneFrame;

use crate::constants::{
    LEAST_GRID_COLUMNS, LEAST_GRID_ROWS, LEAST_PANE_COLUMNS, LEAST_PANE_ROWS, PANE_FLOOR_SLACK,
};
use crate::hit::Hit;
use crate::view::{Context, View};

// One pane's shell, as its frame says it is: the screen's rows as one
// grid of cells from the pane's top left, shown only inside the pane.
// Its bounds are the pane's place. The old Flux kept room round all
// its panes together (`[window]` padding) and none inside a pane, so
// there is no inset here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PaneView<'a> {
    pub(crate) frame: &'a PaneFrame,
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
    // No cell past the screen's own size, whatever the frame holds.
    fn rows(self, context: Context<'_>) -> Vec<CellRow> {
        let size = self.frame.size();
        (0..size.rows)
            .zip(self.frame.rows())
            .filter_map(|(row, written)| {
                let cells: Vec<Cell> = (0..size.columns)
                    .zip(written.cells())
                    .filter(|(_, cell)| !cell.is_blank())
                    .map(|(column, cell)| Cell {
                        weight: context.terminal.weight,
                        slant: context.terminal.slant,
                        ..Cell::new(column, cell.character(), context.theme.foreground)
                    })
                    .collect();
                (!cells.is_empty()).then_some(CellRow { row, cells })
            })
            .collect()
    }
}

impl View for PaneView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let grid = CellGrid {
            origin: bounds.origin,
            size: context.terminal.size,
            rows: self.rows(context),
            fills: Vec::new(),
        };
        list.clip(bounds, |list| list.cell_grid(grid));
    }

    // The main area says which pane a point is in.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}

#[cfg(test)]
mod tests {
    use flux_font::CellSize;
    use flux_math::{GridSize, Point, Rect, Size};

    use super::{floor, grid_size};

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
