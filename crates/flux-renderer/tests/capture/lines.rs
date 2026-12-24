use flux_color::Color;
use flux_drawlist::{CellGrid, CellRow, DrawList};
use flux_math::num::f32_from_u32;
use flux_math::{PixelSize, Point, Rect};
use flux_renderer::Frame;

use crate::helpers::{
    MENLO_SIZE, NEAREST, RED, RED_INK, TALL, WHITE, area, capture_in, cell_in, drawn, faces,
    in_cell, is_inked, row_of,
};

const LIGHT_BOX: [&str; 3] = ["┌──┐", "│  │", "└──┘"];
const ROUND_BOX: [&str; 3] = ["╭──╮", "│  │", "╰──╯"];
const HALF_CLEAR: Color = Color::new(1.0, 0.0, 0.0, 0.5);

fn rows(lines: &[&str], ink: Color) -> Vec<CellRow> {
    (0_u16..)
        .zip(lines)
        .map(|(row, characters)| row_of(row, characters, ink))
        .collect()
}

fn paper(pixel: [u8; 4]) -> u8 {
    let [_, green, ..] = pixel;
    green
}

// Whether the text's color covers more than a sixth of a pixel: the
// steps of an arc one pixel thick are fainter than its line.
fn is_ink(pixel: [u8; 4]) -> bool {
    paper(pixel) < 212
}

// How many pieces the ink is in, and how many the paper, a piece
// being what is reached by steps up, down, left and right: a ring is
// one of ink and two of paper, and one with a pixel missing is not.
fn pieces(frame: &Frame) -> (usize, usize) {
    let (width, height) = (frame.width(), frame.height());
    let ink = |(x, y)| frame.pixel(x, y).map(is_ink);
    let at = |(x, y): (u32, u32)| usize::try_from(y * width + x).expect("a place in the frame");
    let mut seen = vec![false; at((0, height))];
    let mut found = (0, 0);
    for start in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
        if seen[at(start)] {
            continue;
        }
        let kind = ink(start);
        if kind == Some(true) {
            found.0 += 1;
        } else {
            found.1 += 1;
        }
        let mut next = vec![start];
        while let Some((x, y)) = next.pop() {
            if ink((x, y)) != kind || kind.is_none() || seen[at((x, y))] {
                continue;
            }
            seen[at((x, y))] = true;
            next.extend([(x + 1, y), (x, y + 1)]);
            next.extend(x.checked_sub(1).map(|left| (left, y)));
            next.extend(y.checked_sub(1).map(|above| (x, above)));
        }
    }
    found
}

#[track_caller]
fn assert_pieces(lines: [&str; 3], wanted: (usize, usize)) {
    for face in faces() {
        let Some((frame, _)) = drawn(face, (5, 3), rows(&lines, RED_INK), Vec::new()) else {
            return;
        };
        assert_eq!(pieces(&frame), wanted, "{lines:?} in {face:?}");
    }
}

// The font's own `│` is as tall as its ink, so with lines three times
// the text's size apart the box is in pieces.
#[test]
fn a_box_is_one_unbroken_ring_in_every_stroke() {
    assert_pieces(LIGHT_BOX, (1, 2));
    assert_pieces(["┏━━┓", "┃  ┃", "┗━━┛"], (1, 2));
    assert_pieces(ROUND_BOX, (1, 2));
}

#[test]
fn a_double_box_is_one_ring_inside_another() {
    assert_pieces(["╔══╗", "║  ║", "╚══╝"], (2, 3));
}

// Four rooms and the outside. The double one is an outer ring and
// one round each room, with one gap between them all.
#[test]
fn a_table_with_tees_and_a_cross_has_no_gap() {
    assert_pieces(["┌─┬─┐", "├─┼─┤", "└─┴─┘"], (1, 5));
    assert_pieces(["╭─┬─╮", "├─┼─┤", "╰─┴─╯"], (1, 5));
    assert_pieces(["┏━┳━┓", "┣━╋━┫", "┗━┻━┛"], (1, 5));
    assert_pieces(["╔═╦═╗", "╠═╬═╣", "╚═╩═╝"], (5, 6));
}

// No line leaves a pixel part covered: each of its edges is on one.
#[test]
fn a_part_clear_color_is_one_color_on_every_pixel_of_every_line() {
    let lines: String = ('\u{2500}'..='\u{257f}')
        .filter(|character| !"╭╮╯╰╱╲╳".contains(*character))
        .collect();
    for face in faces() {
        let rows = rows(&["─", &lines], HALF_CLEAR);
        let Some((frame, cell)) = drawn(face, (128, 2), rows, Vec::new()) else {
            return;
        };
        let whole = area(&frame, 0..frame.width(), 0..frame.height());
        let middle = NEAREST..NEAREST + cell.height;
        let mixed = area(&frame, NEAREST..NEAREST + 1, middle)
            .into_iter()
            .flatten()
            .find(|pixel| *pixel != WHITE)
            .expect("the first line");
        let colors = whole.into_iter().flatten();
        let other = colors.filter(|pixel| *pixel != WHITE && *pixel != mixed);
        assert_eq!(other.count(), 0, "{face:?}");
    }
}

// Nor is a pixel of an arc in more of the color than a line is.
#[test]
fn a_round_box_in_a_part_clear_color_is_nowhere_darker_than_its_lines() {
    for face in faces() {
        let rows = rows(&ROUND_BOX, HALF_CLEAR);
        let Some((frame, cell)) = drawn(face, (4, 3), rows, Vec::new()) else {
            return;
        };
        let darkest = |xs, ys| {
            let pixels = area(&frame, xs, ys).into_iter().flatten().map(paper);
            pixels.min().expect("a pixel")
        };
        let second = NEAREST + cell.width;
        let line = darkest(second..second + cell.width, NEAREST..NEAREST + cell.height);
        assert!(line < 255);
        assert_eq!(
            darkest(0..frame.width(), 0..frame.height()),
            line,
            "{face:?}"
        );
    }
}

// Where an arc runs to its cell's edge it is the square corner, to
// the pixel and to the color, in a tall cell as in a short one: so it
// meets the line beside it and the line under or over it. Its own
// corner is clear.
#[test]
fn an_arc_is_its_square_corner_at_the_two_edges_it_runs_to_and_clear_at_the_corner() {
    for face in faces() {
        let draw = |lines: &[&str]| drawn(face, (4, 3), rows(lines, RED_INK), Vec::new());
        let (Some((round, cell)), Some((square, _))) = (draw(&ROUND_BOX), draw(&LIGHT_BOX)) else {
            return;
        };
        let (last_column, last_row) = (3, 2);
        for y in 0..round.height() {
            for x in 0..round.width() {
                let bends = in_cell(x, y, cell).is_some_and(|at| {
                    let in_a_corner = (at.column == 0 || at.column == last_column)
                        && (at.row == 0 || at.row == last_row);
                    let along = if at.column == 0 {
                        cell.width - 1 - at.x
                    } else {
                        at.x
                    };
                    let down = if at.row == 0 {
                        cell.height - 1 - at.y
                    } else {
                        at.y
                    };
                    in_a_corner && along > 0 && down > 0
                });
                if !bends {
                    assert_eq!(
                        round.pixel(x, y),
                        square.pixel(x, y),
                        "{face:?}: pixel {x}, {y}"
                    );
                }
            }
        }
        let first_ink = |frame: &Frame| {
            let cells = (0..cell.height).flat_map(|y| (0..cell.width).map(move |x| (x, y)));
            let inked = |(x, y): &(u32, u32)| frame.pixel(NEAREST + x, NEAREST + y) == Some(RED);
            cells.into_iter().find(inked).expect("the corner's line")
        };
        let (x, y) = first_ink(&square);
        let corner = round.pixel(NEAREST + x, NEAREST + y).expect("a pixel");
        assert!(!is_ink(corner), "{face:?}: {corner:?} is not clear");
    }
}

// The box an arc is a corner of is larger than its cell: none of it
// shows in the cells around, nor past the grid's own clip.
#[test]
fn an_arc_shows_nothing_past_its_cell_or_its_grid_s_clip() {
    let (terminal, scale) = TALL;
    let lines = [" ╭ ╮ ", "     ", " ╰ ╯ "];
    let Some((frame, cell)) = drawn(TALL, (5, 3), rows(&lines, RED_INK), Vec::new()) else {
        return;
    };
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let has_an_arc = in_cell(x, y, cell).is_some_and(|at| {
                (at.column == 1 || at.column == 3) && (at.row == 0 || at.row == 2)
            });
            let clear = frame.pixel(x, y) == Some(WHITE);
            assert!(has_an_arc || clear, "pixel {x}, {y}");
        }
    }
    let Some((in_points, _)) = cell_in(terminal, scale) else {
        return;
    };
    let shown = cell.height * 3 / 4;
    let clip = Rect::new(0.0, 0.0, in_points.width, scale.points(f32_from_u32(shown)));
    let mut list = DrawList::new();
    list.clip(clip, |list| {
        list.cell_grid(CellGrid {
            origin: Point::new(0.0, 0.0),
            size: MENLO_SIZE,
            rows: rows(&["╭"], RED_INK),
            fills: Vec::new(),
        });
    });
    let size = PixelSize {
        width: 2 * cell.width,
        height: 2 * cell.height,
    };
    let Some(cut) = capture_in(terminal, scale, size, &list) else {
        return;
    };
    assert!(is_inked(&cut, 0..cell.width, shown - 1..shown));
    assert!(!is_inked(&cut, 0..size.width, shown..size.height));
    assert!(!is_inked(&cut, cell.width..size.width, 0..size.height));
}
