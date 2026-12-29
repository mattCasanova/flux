mod blocks;
mod picked;
mod scroll_bar;
mod stuck;

pub use blocks::BlockSpot;

use std::time::Instant;

use flux_cells::Cell as Written;
use flux_drawlist::{Cell as Drawn, CellGrid, CellRow, DrawList, Fill};
use flux_font::CellSize;
use flux_math::num::floor_u16;
use flux_math::{GridSize, PaneHeights, Point, Rect, RowPart, RowsTall, Size};
use flux_paneframe::{PaneFrame, RowRun};

use crate::block_header::BlockHeader;
use crate::constants::{
    HEADER_HEIGHT, LEAST_GRID_COLUMNS, LEAST_GRID_ROWS, LEAST_PANE_COLUMNS, LEAST_PANE_ROWS,
    PANE_FLOOR_SLACK,
};
use crate::cursor::{DrawnCursor, DrawnIn};
use crate::frames::BoxShown;
use crate::hit::Hit;
use crate::input_box::{BoxView, input_box_height, points_tall};
use crate::look::{Look, Looks};
use crate::pane_spot::{OutputSpot, PaneSpot};
use crate::view::{Context, View};
use crate::wide::{in_view, shows_within};

// One pane's shell, as its frame says it is: the frame's rows as a grid
// of cells from the pane's top left, or more than one where strips stand
// among them, shown only inside the pane.
// Its bounds are the pane's place. The old Flux kept room round all
// its panes together (`[window]` padding) and none inside a pane, so
// there is no inset here.
//
// A frame between two rows has a part of its first row off its top:
// the grid then starts that part of a cell above the pane,
// in points, and is cut to the pane as ever, so a row slides in at
// the pane's foot as one slides out at its top.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PaneView<'a> {
    pub(crate) frame: &'a PaneFrame,
    // Whether a key typed now goes to this pane, of a window that
    // has the keyboard: its cursor is drawn by it.
    pub(crate) typed_at: bool,
    pub(crate) running_since: Option<Instant>,
    pub(crate) input_box: Option<BoxShown<'a>>,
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

// What its place has past its whole rows, which is none where a room a
// hair short, or shorter than a row, was given one all the same; and how
// much of it a command's header takes, and the box. What is typed in that is
// whoever has its text to add (`InputBox::fit`).
pub(crate) fn heights(place: Rect, cell: CellSize) -> PaneHeights {
    let whole = f32::from(grid_size(place, cell).rows);
    PaneHeights {
        over: RowPart::new(place.size.height / cell.height - whole),
        strip: RowsTall::new(HEADER_HEIGHT / cell.height),
        input_box: input_box_height(cell),
        box_grows: RowsTall::NONE,
    }
}

// The old Flux's: so many rows over the box.
pub(crate) fn floor(cell: CellSize) -> Size {
    Size::new(
        (f32::from(LEAST_PANE_COLUMNS) + PANE_FLOOR_SLACK) * cell.width,
        (f32::from(LEAST_PANE_ROWS) + PANE_FLOOR_SLACK) * cell.height + points_tall(cell),
    )
}

impl<'a> PaneView<'a> {
    // One for each run of rows with no strip between them, as a strip is
    // no whole number of rows: so each grid has its own corner, and what
    // is in it is on whole cells from there. No cell past the rows and
    // columns the frame says are drawn, whatever rows it holds. The
    // cursor is a fill of the grid's its row is in, added after every
    // row's own, so it is on its cell's pixels and over what is behind
    // that cell; a character under a block is drawn in the color that
    // shows on it.
    fn grids(self, bounds: Rect, context: Context<'_>) -> Vec<CellGrid> {
        let columns = self.frame.size().columns;
        let looks = Looks::new(context);
        let font = context.terminal.font().size;
        let one_cell = context.text.cell(font);
        let box_has_the_keys = self.input_box.is_some_and(|shown| shown.has_keys);
        let cursor = DrawnCursor::of(
            self.frame,
            DrawnIn {
                cell: one_cell,
                settings: context.terminal.cursor(),
                typed_at: self.typed_at,
            },
        )
        .filter(|_| !box_has_the_keys);
        // In the off half of its turn the cell is drawn as if no cursor
        // were on it.
        let cursor = cursor.filter(|_| context.cursor_is_on || !self.typed_at);
        let grid = |run: RowRun| {
            let down = run.top.get() * one_cell.height;
            let mut grid = CellGrid {
                origin: Point::new(bounds.origin.x, bounds.origin.y + down),
                size: font,
                rows: Vec::new(),
                fills: Vec::new(),
            };
            // It may be on a row the frame holds nothing for.
            let here = cursor
                .as_ref()
                .and_then(|cursor| Some((cursor, cursor.row_in(run.rows.clone())?)));
            let first = run.rows.start;
            let lines = self.frame.rows().iter().enumerate().skip(first);
            for (row, (index, line)) in (0..).zip(lines.take(run.rows.len())) {
                let written = in_view(line, columns);
                let on_this = here.filter(|(_, its)| *its == row).map(|(it, _)| it);
                let is_typed = self.frame.is_typed(index);
                let shown = looks_of((written, is_typed), looks, on_this);
                let cells = drawn_cells(written, &shown);
                if !cells.is_empty() {
                    grid.rows.push(CellRow { row, cells });
                }
                grid.fills.extend(fills(row, &shown));
                let selected = self.frame.selected_on(index);
                let selected = selected.map(|taken| taken.start..taken.end.min(columns));
                let mark = context.theme.ui.selection;
                grid.fills
                    .extend(selected.map(|taken| Fill::new(row, taken, mark)));
            }
            let color = context.theme.ui.cursor;
            grid.fills
                .extend(here.map(|(it, row)| it.clone().fill(row, color)));
            grid
        };
        self.frame.runs().into_iter().map(grid).collect()
    }

    // Where its rows are in view, and under them the box at its foot, where
    // the frame has room for one.
    fn parted(self, bounds: Rect, context: Context<'_>) -> (Rect, Option<(BoxView<'a>, Rect)>) {
        let Some(room) = self.frame.input_box() else {
            return (bounds, None);
        };
        let Rect { origin, size } = bounds;
        let cell = context.text.cell(context.terminal.font().size).height;
        let tall = room.tall.get() * cell;
        let above = size.height - tall;
        let view = BoxView {
            room,
            columns: self.frame.size().columns,
            typed_at: self.typed_at,
            shown: self.input_box,
        };
        (
            Rect::new(origin.x, origin.y, size.width, above),
            Some((
                view,
                Rect::new(origin.x, origin.y + above, size.width, tall),
            )),
        )
    }

    pub(crate) fn spot(self, bounds: Rect, at: Point, context: Context<'_>) -> PaneSpot {
        let (_, input_box) = self.parted(bounds, context);
        let in_the_box = input_box.filter(|(_, place)| at.y >= place.origin.y);
        in_the_box
            .and_then(|(view, place)| view.byte_at(place, at, context))
            .map_or_else(
                || PaneSpot::Output(self.output_spot(bounds, at, context)),
                PaneSpot::Box,
            )
    }

    pub(crate) fn box_place(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        self.parted(bounds, context).1.map(|(_, place)| place)
    }

    pub(crate) fn box_byte(self, bounds: Rect, at: Point, context: Context<'_>) -> Option<usize> {
        let (view, place) = self.parted(bounds, context).1?;
        view.byte_at(place, at, context)
    }

    // Held to the pane's rows, wherever the point is.
    pub(crate) fn output_spot(self, bounds: Rect, at: Point, context: Context<'_>) -> OutputSpot {
        let (rows, _) = self.parted(bounds, context);
        let cell = context.text.cell(context.terminal.font().size);
        let down = at.y.min(rows.bottom() - 1.0) - rows.origin.y;
        let across = (at.x - rows.origin.x) / cell.width;
        let column = |its: f32| floor_u16(its).min(self.frame.size().columns);
        let over = if at.y < rows.origin.y {
            rows.origin.y - at.y
        } else {
            (rows.bottom() - at.y).min(0.0)
        };
        OutputSpot {
            down: RowsTall::new(down / cell.height).into(),
            on: column(across),
            between: column(across.round()),
            over: over / cell.height,
        }
    }

    pub(crate) fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        let (_, input_box) = self.parted(bounds, context);
        let (view, place) = input_box?;
        view.caret_area(place, context)
    }

    pub(crate) fn up_to_the_caret(
        self,
        bounds: Rect,
        at: usize,
        context: Context<'_>,
    ) -> Option<Rect> {
        let (_, input_box) = self.parted(bounds, context);
        let (view, place) = input_box?;
        view.up_to_the_caret(place, at, context)
    }

    // In the room the frame leaves above each prompt in view, as tall as
    // it says.
    fn headers(self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let cell = context.text.cell(context.terminal.font().size).height;
        let tall = self.frame.strip_height().get() * cell;
        for strip in self.frame.strips() {
            let top = bounds.origin.y + strip.top.get() * cell;
            BlockHeader {
                heads: &strip.heads,
                since: self.running_since,
            }
            .draw(
                Rect::new(bounds.origin.x, top, bounds.size.width, tall),
                context,
                list,
            );
        }
    }
}

// Of a row, and of whether it is a line typed at a prompt.
fn looks_of(
    (written, is_typed): (&[Written], bool),
    looks: Looks<'_>,
    cursor: Option<&DrawnCursor>,
) -> Vec<Look> {
    (0..)
        .zip(written)
        .map(|(column, cell)| {
            let own = looks.of(*cell);
            let look = if is_typed { Looks::typed(own) } else { own };
            if cursor.is_some_and(|cursor| cursor.covers(column)) {
                looks.under_a_block(look)
            } else {
                look
            }
        })
        .collect()
}

fn drawn_cells(written: &[Written], shown: &[Look]) -> Vec<Drawn> {
    (0..)
        .zip(written)
        .zip(shown)
        .filter_map(|((column, cell), look)| {
            let cell = drawn(column, *cell, *look)?;
            Some(match shows_within(written, column) {
                Some(columns) => cell.within(columns),
                None => cell,
            })
        })
        .collect()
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
        let grids = self.grids(bounds, context);
        let (rows, input_box) = self.parted(bounds, context);
        list.clip(rows, |list| {
            picked::draw(self.frame, rows, context, list);
            for grid in grids {
                list.cell_grid(grid);
            }
            self.headers(bounds, context, list);
            stuck::draw(*self, bounds, context, list);
            self.draw_button(bounds, context, list);
            scroll_bar::draw(self.frame, rows, context, list);
        });
        if let Some((view, place)) = input_box {
            list.clip(place, |list| view.draw(place, context, list));
        }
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
    use crate::input_box::points_tall;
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
    fn the_floor_is_twenty_columns_and_two_rows_and_half_a_cell_of_each_over_the_box() {
        assert_eq!(floor(CELL), Size::new(164.0, 75.0));
        let larger = CellSize {
            width: 10.0,
            height: 22.0,
        };
        assert_eq!(floor(larger), Size::new(205.0, 96.0));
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
            assert_eq!(grid_size(place, cell).columns, 20, "{cell:?}");
            let above = place.size.height - points_tall(cell);
            assert_eq!(cell.fit(Size::new(0.0, above)).rows, 2, "{cell:?}");
        }
    }
}
