//! Block and box characters, drawn by rule on the pixels their cells
//! cover. Which pixels a cell covers is read from the GPU itself: a
//! frame of blank cells, each with a background whose color names its
//! column and row. That is the rule a cell's background is filled by
//! (a pixel is the cell's when its center is in the cell, the left
//! and top edges in), as this GPU applies it: it moves an edge onto
//! its own grid of fractions of a pixel first, so an edge a hair past
//! a half counts as on it. The tests never ask the code they test.

use super::cells::{INK, PAPER, cell, paper_grid, view};
use super::pixels::{menlo, renderer, rgba};
use flux_renderer::{Frame, PaneView, Renderer, TerminalFont};
use flux_types::{CellData, CellFlags, Color, TerminalGrid, num};

mod colors;
mod lines;

/// A pane's first cell on a 1x screen, where no edge is a whole
/// pixel and the left edge is on a pixel's center, a tie (the scene
/// `pane-styles-italic-font` is drawn here).
const ONE_X: [f32; 2] = [8.5, 42.25];

/// The same place on a 2x screen: there the top edge is the tie.
const TWO_X: [f32; 2] = [17.0, 84.5];

/// Menlo at `size` pixels, its lines `line_height` times that.
#[cfg(test)]
fn set_font(renderer: &mut Renderer, size: f32, line_height: f32) {
    let font = TerminalFont {
        line_height,
        ..menlo(size)
    };
    renderer.rebuild_font(font).unwrap();
}

/// `grid` drawn as a pane at `origin`.
#[cfg(test)]
fn capture(renderer: &mut Renderer, grid: &TerminalGrid, origin: [f32; 2]) -> Frame {
    let place = PaneView {
        origin,
        ..view(false)
    };
    renderer.set_pane_grid(1, grid, place);
    renderer.capture().unwrap()
}

/// The background of cell (`col`, `row`) in the frame of owners: its
/// column and row in sixteenths of red and green, the blue full.
fn owner_color(col: usize, row: usize) -> Color {
    let part = |n: usize| num::f32_from_usize(n * 16) / 255.0;
    Color::new(part(col), part(row), 1.0, 1.0)
}

/// A grid whose every cell is blank, on the background that names
/// it.
fn owner_grid() -> TerminalGrid {
    let mut grid = paper_grid();
    for row in 0..grid.rows {
        for col in 0..grid.cols {
            let named = CellData {
                bg: owner_color(col, row),
                ..cell(' ', CellFlags::empty())
            };
            grid.set(row, col, named);
        }
    }
    grid
}

/// The frame of owners: [`owner_grid`] drawn at `origin`.
#[cfg(test)]
fn owners(renderer: &mut Renderer, origin: [f32; 2]) -> Frame {
    capture(renderer, &owner_grid(), origin)
}

/// `check` on a 1x screen at 14 px and a 2x one at 28 px, the font
/// set for each with its lines 1.2 times its size. Nothing is run
/// where no GPU is to be had.
#[cfg(test)]
fn on_both_screens(mut check: impl FnMut(&mut Renderer, f32, [f32; 2])) {
    let Some(mut renderer) = renderer() else {
        return;
    };
    for (size, origin) in [(14.0, ONE_X), (28.0, TWO_X)] {
        set_font(&mut renderer, size, 1.2);
        check(&mut renderer, size, origin);
    }
}

/// The cell (column, row) whose background covers pixel (`px`, `py`)
/// in `owners`, or `None` where the window shows.
fn owner(owners: &Frame, px: u32, py: u32) -> Option<(usize, usize)> {
    let [red, green, blue, _] = owners.pixel(px, py);
    (blue == 255).then(|| (usize::from(red / 16), usize::from(green / 16)))
}

/// `rows` written from column 0 of a blank grid in `INK` on `PAPER`,
/// drawn at `origin`.
#[cfg(test)]
fn draw(renderer: &mut Renderer, origin: [f32; 2], rows: &[&str]) -> Frame {
    let mut grid = paper_grid();
    for (row, text) in rows.iter().enumerate() {
        for (col, character) in text.chars().enumerate() {
            grid.set(row, col, cell(character, CellFlags::empty()));
        }
    }
    capture(renderer, &grid, origin)
}

/// The rectangle (x, y, width, height) of the cell at (`col`, `row`)
/// of a pane at `origin`.
fn cell_rect(renderer: &Renderer, origin: [f32; 2], col: usize, row: usize) -> [f32; 4] {
    let metrics = renderer.cell_metrics();
    let [x, y] = origin;
    [
        x + num::f32_from_usize(col) * metrics.width,
        y + num::f32_from_usize(row) * metrics.height,
        metrics.width,
        metrics.height,
    ]
}

/// Every pixel of the first `cols` by `rows` cells of a pane at
/// `origin`, and two more on each side.
fn region(renderer: &Renderer, origin: [f32; 2], cols: usize, rows: usize) -> Vec<(u32, u32)> {
    let [x, y, ..] = cell_rect(renderer, origin, 0, 0);
    let [far_x, far_y, ..] = cell_rect(renderer, origin, cols, rows);
    let from = |edge: f32| num::u32_from_f32(edge.floor() - 2.0);
    let to = |edge: f32| num::u32_from_f32(edge.ceil() + 2.0);
    let across = from(x)..to(far_x);
    (from(y)..to(far_y))
        .flat_map(|py| across.clone().map(move |px| (px, py)))
        .collect()
}

/// Two rows of two `█` are one solid block: every pixel the four
/// cells' backgrounds cover is the text color, exactly, and no pixel
/// past them is, at three sizes of text and two line heights, on a 1x
/// and a 2x screen, at a place where no edge is a whole pixel. The
/// pixel on the tie (column 8 at 1x, row 84 at 2x) is the cell's, and
/// the text color. (Before, a `█` was the font's: 5 pixels short of the
/// row below at the default size, with a soft column between two. A
/// build that snaps an edge with `round` leaves the tie pixel out.)
#[test]
fn full_blocks_cover_every_pixel_their_cells_cover() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let screens = [
        (14.0, ONE_X),
        (15.25, ONE_X),
        (20.0, ONE_X),
        (28.0, TWO_X),
        (30.5, TWO_X),
        (40.0, TWO_X),
    ];
    for (size, origin) in screens {
        for line_height in [1.2, 1.5] {
            set_font(&mut renderer, size, line_height);
            let owners = owners(&mut renderer, origin);
            let frame = draw(&mut renderer, origin, &["██", "██"]);
            let what = format!("{size} px, lines {line_height}, at {origin:?}");
            let [x, y, width, height] = cell_rect(&renderer, origin, 0, 0);
            let middle = |edge: f32, size: f32| num::u32_from_f32(edge + size / 2.0);
            let tie = if origin == ONE_X {
                (8, middle(y, height))
            } else {
                (middle(x, width), 84)
            };
            assert_eq!(
                owner(&owners, tie.0, tie.1),
                Some((0, 0)),
                "{what}: the tie"
            );
            assert_eq!(frame.pixel(tie.0, tie.1), rgba(INK), "{what}: the tie");
            for (px, py) in region(&renderer, origin, 2, 2) {
                let inside =
                    matches!(owner(&owners, px, py), Some((col, row)) if col < 2 && row < 2);
                let ink = frame.pixel(px, py) == rgba(INK);
                assert_eq!(ink, inside, "{what}: pixel ({px}, {py})");
            }
        }
    }
}

/// The near tie: at 14 px on a 1x screen, column 7 begins at
/// 67.5009766, a thousandth of a pixel past the center of pixel 67.
/// Which column has pixel 67 is the GPU's to say (this one moves the
/// edge onto the center first and gives it to column 7; a finer grid
/// would give it to column 6). Whichever has it, column 6's `▐` and
/// column 7's `▌` cover exactly the pixels of their own column there.
/// (A build that puts every edge on a whole pixel by `ceil(edge -
/// 0.5)`, as the design round had it, leaves pixel 67 bare under
/// column 7's `▌` on this GPU: a seam in Claude Code's mascot.)
#[test]
fn a_near_tie_edge_is_where_the_gpu_puts_it() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    set_font(&mut renderer, 14.0, 1.2);
    let [edge, ..] = cell_rect(&renderer, ONE_X, 7, 0);
    assert!((edge - 67.500_98).abs() < 1e-4, "column 7 begins at {edge}");
    let owners = owners(&mut renderer, ONE_X);
    let frame = draw(&mut renderer, ONE_X, &["      ▐", "       ▌"]);
    for (row, drawn) in [(0, 6), (1, 7)] {
        let [_, y, _, height] = cell_rect(&renderer, ONE_X, 0, row);
        let py = num::u32_from_f32(y + height / 2.0);
        for px in 66..=68 {
            let mine = owner(&owners, px, py) == Some((drawn, row));
            let ink = frame.pixel(px, py) == rgba(INK);
            assert_eq!(ink, mine, "row {row}: pixel ({px}, {py})");
        }
    }
}

/// Cells (1, 0) and (2, 0) of `grid` made one wide cell.
fn make_wide(grid: &mut TerminalGrid) {
    let mut first = *grid.get(0, 1);
    first.flags |= CellFlags::WIDE_CHAR;
    grid.set(0, 1, first);
    let mut second = *grid.get(0, 2);
    second.flags |= CellFlags::WIDE_SPACER;
    grid.set(0, 2, second);
}

/// A `█` in a wide cell (two columns) covers every pixel the wide
/// cell's background covers, both columns of it. (A build that draws
/// a character by rule one column wide whatever its cell leaves the
/// second column bare.)
#[test]
fn a_wide_block_covers_both_its_columns() {
    on_both_screens(|renderer, size, origin| {
        let mut grid = owner_grid();
        make_wide(&mut grid);
        let owners = capture(renderer, &grid, origin);
        let mut grid = paper_grid();
        grid.set(0, 1, cell('█', CellFlags::empty()));
        make_wide(&mut grid);
        let frame = capture(renderer, &grid, origin);
        let mut covered = 0;
        for (px, py) in region(renderer, origin, 4, 1) {
            let mine = owner(&owners, px, py) == Some((1, 0));
            let ink = frame.pixel(px, py) == rgba(INK);
            assert_eq!(ink, mine, "{size} px: pixel ({px}, {py})");
            covered += usize::from(mine);
        }
        let [.., width, height] = cell_rect(renderer, origin, 1, 0);
        let one_cell = num::f32_from_usize(covered) / (width * height);
        assert!(
            one_cell > 1.8,
            "{size} px: the wide cell is {one_cell} cells"
        );
    });
}

/// Which quadrants of a cell a character of Claude Code's mascot
/// fills: upper left, upper right, lower left, lower right.
#[cfg(test)]
fn quadrants(character: char) -> [bool; 4] {
    match character {
        '█' => [true; 4],
        '▐' => [false, true, false, true],
        '▌' => [true, false, true, false],
        '▛' => [true, true, true, false],
        '▜' => [true, true, false, true],
        '▝' => [false, true, false, false],
        '▘' => [true, false, false, false],
        ' ' => [false; 4],
        other => panic!("{other:?} is not in the mascot"),
    }
}

/// Claude Code's mascot.
const MASCOT: [&str; 3] = [" ▐▛███▜▌", "▝▜█████▛▘", "  ▘▘ ▝▝"];

/// Whether pixel (`px`, `py`) of the cell at `rect` is in one of the
/// `filled` quadrants; `None` within a pixel and a half of the cell's
/// middle lines, where its halves meet (the pure tests hold those).
fn in_filled(rect: [f32; 4], px: u32, py: u32, filled: [bool; 4]) -> Option<bool> {
    let [x, y, width, height] = rect;
    let (middle_x, middle_y) = (x + width / 2.0, y + height / 2.0);
    let (cx, cy) = (num::f32_from_u32(px) + 0.5, num::f32_from_u32(py) + 0.5);
    if (cx - middle_x).abs() < 1.5 || (cy - middle_y).abs() < 1.5 {
        return None;
    }
    let [upper_left, upper_right, lower_left, lower_right] = filled;
    Some(match (cy < middle_y, cx < middle_x) {
        (true, true) => upper_left,
        (true, false) => upper_right,
        (false, true) => lower_left,
        (false, false) => lower_right,
    })
}

/// The mascot follows its quadrants, cell by cell: the text color
/// where a quadrant is filled, the cell's background where it is not
/// and in its spaces, to the last pixel of every cell. (A build that
/// fills the mascot's whole box fails; so does the font, which leaves
/// the top of each row, and so does a build whose edges miss the
/// pixels the GPU gives each cell's background.)
#[test]
fn the_mascot_follows_its_quadrants() {
    on_both_screens(|renderer, size, origin| {
        let owners = owners(renderer, origin);
        let frame = draw(renderer, origin, &MASCOT);
        for (px, py) in region(renderer, origin, 9, 3) {
            let got = frame.pixel(px, py);
            let Some((col, row)) = owner(&owners, px, py) else {
                assert_ne!(got, rgba(INK), "{size} px: ({px}, {py}) is no cell's");
                continue;
            };
            let character = MASCOT.get(row).and_then(|text| text.chars().nth(col));
            let filled = quadrants(character.unwrap_or(' '));
            let rect = cell_rect(renderer, origin, col, row);
            let Some(on) = in_filled(rect, px, py, filled) else {
                continue;
            };
            let want = rgba(if on { INK } else { PAPER });
            let what = format!("{size} px: {character:?} at ({col}, {row})");
            assert_eq!(got, want, "{what}: pixel ({px}, {py})");
        }
    });
}
