use std::ops::Range;

use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellText, Fill};
use flux_font::{Face, Font};
use flux_math::num::f32_from_u32;
use flux_math::{PixelSize, Point, Scale};

use crate::atlas::Uv;
use crate::cell_fill::{TextIn, areas};
use crate::cell_glyphs::Look;
use crate::clip::Clipped;
use crate::quad::{Paint, PixelRect, Quad, Shape};
use crate::ruled::{self, Drawn, Parts};
use crate::to_quads::{ToQuads, glyph_quad, whole_pixel};

// Where a grid's cells are, in pixels. The grid's corner goes on a
// whole pixel once and each cell is whole cells from it, across and
// down, so every cell's edge is on a pixel: column 80 is 80 cells
// along and row 24 is 24 cells down at any scale, and what fills a
// cell meets what fills the next. Each column or each row put on its
// own nearest pixel would go a pixel to and fro wherever the corner
// is half way between two. The old Flux's cells were part pixels
// wide, and it nudged each edge onto a pixel as it drew (`snap.rs`),
// with columns of unequal widths.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    left: f32,
    top: f32,
    cell_width: f32,
    cell_height: f32,
}

impl Grid {
    const fn new(origin: Point, cell: PixelSize, scale: Scale) -> Self {
        Self {
            left: whole_pixel(origin.x, scale),
            top: whole_pixel(origin.y, scale),
            cell_width: f32_from_u32(cell.width),
            cell_height: f32_from_u32(cell.height),
        }
    }

    fn corner(self, column: u16, row: u16) -> (f32, f32) {
        (
            f32::from(column).mul_add(self.cell_width, self.left),
            f32::from(row).mul_add(self.cell_height, self.top),
        )
    }

    // None where the span holds no column.
    fn span(self, row: u16, columns: &Range<u16>) -> Option<PixelRect> {
        if columns.is_empty() {
            return None;
        }
        let (left, top) = self.corner(columns.start, row);
        let (right, _) = self.corner(columns.end, row);
        Some(PixelRect {
            left,
            top,
            right,
            bottom: top + self.cell_height,
        })
    }

    // Cut at the sides alone: in a cell shorter than its text a wide
    // character reaches past the top and the foot, as a letter does.
    fn sides(self, column: u16, columns: u16) -> PixelRect {
        let (left, _) = self.corner(column, 0);
        PixelRect {
            left,
            right: f32::from(columns).mul_add(self.cell_width, left),
            ..PixelRect::EVERYWHERE
        }
    }
}

// The fills under the text, in the grid's order, then every
// character, then the fills over it, in that order too: a character
// that reaches past its cell is not painted out by what is behind
// the next, and a fill added after another is over it. A cell's
// glyphs are placed in its cell and never by the font's own advance:
// the cell is a whole number of pixels and the advance is not, so a
// row shaped as a line would drift off its columns.
pub(crate) fn add(grid: &CellGrid, to: &mut ToQuads<'_>, out: &mut Clipped<'_>) {
    let scale = to.scale;
    let pixels = to.cells.pixels(to.glyphs, grid.size, scale);
    let cells = Grid::new(grid.origin, pixels, scale);
    let text = TextIn {
        baseline: to.glyphs.mono_baseline(grid.size, scale),
        size: scale.pixels(grid.size),
        left: cells.left,
        cell_width: cells.cell_width,
    };
    let white = to.atlas.white();
    let quads = |fill: &Fill| {
        let (kind, color) = (fill.kind, fill.color);
        let span = cells.span(fill.row, &fill.columns);
        span.into_iter().flat_map(move |span| {
            let (areas, paint) = areas(span, kind, text, scale);
            areas.map(move |area| Quad {
                paint,
                ..solid(area, color, white)
            })
        })
    };
    let under = grid.fills.iter().filter(|fill| !fill.over_text);
    out.extend(under.flat_map(quads));
    for row in &grid.rows {
        for cell in &row.cells {
            let at = At {
                corner: cells.corner(cell.column, row.row),
                cell: pixels,
                text_size: grid.size,
                shows_in: cell.within.map_or(PixelRect::EVERYWHERE, |columns| {
                    cells.sides(cell.column, columns)
                }),
            };
            add_cell(cell, at, to, out);
        }
    }
    let over = grid.fills.iter().filter(|fill| fill.over_text);
    out.extend(over.flat_map(quads));
}

#[derive(Clone, Copy, Debug)]
struct At {
    corner: (f32, f32),
    cell: PixelSize,
    text_size: f32,
    shows_in: PixelRect,
}

fn add_cell(cell: &Cell, at: At, to: &mut ToQuads<'_>, out: &mut Clipped<'_>) {
    if let Some(parts) = by_rule(&cell.text, at.cell) {
        let white = to.atlas.white();
        let parts = parts.into_iter().flatten();
        out.extend(parts.map(|part| ruled_quad(part.drawn(at.corner, cell.color), white)));
    } else {
        let look = Look {
            font: Font {
                face: Face::Mono,
                size: at.text_size,
                weight: cell.weight,
                slant: cell.slant,
            },
            scale: to.scale,
        };
        let glyphs = to.glyphs.cell(to.atlas, to.queue, &cell.text, look);
        let quads = glyphs.iter();
        out.extend(quads.map(|glyph| Quad {
            clip: at.shows_in,
            ..glyph_quad(at.corner, *glyph, cell.color)
        }));
    }
}

// A cluster is the font's: a block with a selector after it asks
// for another picture.
fn by_rule(text: &CellText, cell: PixelSize) -> Option<Parts> {
    match text {
        CellText::Char(character) => ruled::parts(*character, cell),
        CellText::Cluster(_) => None,
    }
}

const fn ruled_quad(part: Drawn, white: Uv) -> Quad {
    Quad {
        shape: part.shape,
        clip: part.clip,
        ..solid(part.area, part.color, white)
    }
}

const fn solid(area: PixelRect, color: Color, white: Uv) -> Quad {
    Quad {
        area,
        uv: white,
        color,
        paint: Paint::Tinted,
        shape: Shape::SQUARE,
        clip: PixelRect::EVERYWHERE,
    }
}

#[cfg(test)]
mod tests {
    use flux_math::{PixelSize, Point, Scale};

    use super::Grid;
    use crate::quad::PixelRect;

    const CELL: PixelSize = PixelSize {
        width: 13,
        height: 25,
    };

    #[test]
    fn column_80_and_row_24_are_whole_cells_from_the_grid_s_first_pixel() {
        let grid = Grid::new(Point::new(10.4, 20.0), CELL, Scale(1.5));
        assert_eq!(grid.corner(0, 0), (16.0, 30.0));
        assert_eq!(grid.corner(80, 0), (1056.0, 30.0));
        assert_eq!(grid.corner(0, 24), (16.0, 630.0));
        assert_eq!(grid.corner(80, 24), (1056.0, 630.0));
    }

    // 37 points at a scale of 1.5 is half a pixel past 55: the grid
    // goes to 56 once, and every column and every row is whole cells
    // from there. Each row put on its own nearest pixel is at 55 and
    // some cells for a third of the rows: a row's place in points, a
    // sum with 16.67 in it, has lost the half by then.
    #[test]
    fn a_grid_between_two_pixels_goes_to_one_of_them_with_every_column_and_row() {
        let grid = Grid::new(Point::new(37.0, 37.0), CELL, Scale(1.5));
        assert_eq!((grid.left, grid.top), (56.0, 56.0));
        for step in 0_u16..200 {
            let along = f32::from(step);
            assert_eq!(
                grid.corner(step, step),
                (along.mul_add(13.0, 56.0), along.mul_add(25.0, 56.0)),
                "{step}"
            );
        }
    }

    #[test]
    fn a_span_of_columns_is_one_area_as_wide_as_its_cells_and_one_cell_tall() {
        let grid = Grid::new(Point::new(37.0, 37.0), CELL, Scale(1.5));
        assert_eq!(
            grid.span(2, &(10..20)),
            Some(PixelRect {
                left: 186.0,
                top: 106.0,
                right: 316.0,
                bottom: 131.0,
            })
        );
        let next = grid.span(2, &(20..21)).expect("a cell");
        let under = grid.span(3, &(10..20)).expect("ten cells");
        assert_eq!((next.left, under.top), (316.0, 131.0));
    }

    #[test]
    fn the_sides_of_a_wide_character_are_whole_cells_and_it_has_no_top_and_no_foot() {
        let grid = Grid::new(Point::new(37.0, 37.0), CELL, Scale(1.5));
        let sides = |right| PixelRect {
            left: 186.0,
            right,
            ..PixelRect::EVERYWHERE
        };
        assert_eq!(grid.sides(10, 2), sides(212.0));
        assert_eq!(grid.sides(10, 1), sides(199.0));
    }

    #[test]
    #[expect(
        clippy::reversed_empty_ranges,
        reason = "a span handed over backwards is the case tested"
    )]
    fn a_span_of_no_columns_is_no_area() {
        let grid = Grid::new(Point::new(0.0, 0.0), CELL, Scale(1.0));
        assert_eq!(grid.span(0, &(5..5)), None);
        assert_eq!(grid.span(0, &(9..5)), None);
    }
}
