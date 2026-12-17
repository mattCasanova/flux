//! Box drawing lines: a box is one ring, and a line lies on the same
//! pixels in every cell it runs through.

use super::{
    INK, ONE_X, TWO_X, cell_rect, draw, on_both_screens, owner, owners, region, renderer, rgba,
    set_font,
};
use flux_renderer::Frame;
use flux_types::num;
use std::collections::BTreeMap;

/// The pixels of `frame` from `from` up to `to` that are `INK`, row
/// by row.
fn ink_mask(frame: &Frame, from: [u32; 2], to: [u32; 2]) -> Vec<Vec<bool>> {
    let ([left, top], [right, bottom]) = (from, to);
    let ink = |px, py| frame.pixel(px, py) == rgba(INK);
    (top..bottom)
        .map(|py| (left..right).map(|px| ink(px, py)).collect())
        .collect()
}

/// The pixels reached from `start` through pixels of the mask equal
/// to the start's, one step up, down, left or right at a time.
#[cfg(test)]
fn reached(mask: &[Vec<bool>], start: (usize, usize)) -> Vec<Vec<bool>> {
    let mut seen = vec![vec![false; mask[0].len()]; mask.len()];
    let kind = mask[start.1][start.0];
    let mut todo = vec![start];
    while let Some((x, y)) = todo.pop() {
        if seen[y][x] || mask[y][x] != kind {
            continue;
        }
        seen[y][x] = true;
        let next = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        let inside = |&(nx, ny): &(usize, usize)| ny < mask.len() && nx < mask[0].len();
        todo.extend(next.into_iter().filter(inside));
    }
    seen
}

/// Whether the ink of `mask` is one ring, and whether it is closed:
/// every pixel of it reached from every other, and no step from the
/// middle of the mask out to its edge. No ink at all is neither.
#[cfg(test)]
fn is_ring(mask: &[Vec<bool>]) -> (bool, bool) {
    let (width, height) = (mask[0].len(), mask.len());
    let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let ring: Vec<(usize, usize)> = all.filter(|&(x, y)| mask[y][x]).collect();
    let Some(&first) = ring.first() else {
        return (false, false);
    };
    let joined = reached(mask, first);
    let whole = ring.iter().all(|&(x, y)| joined[y][x]);
    let room = reached(mask, (width / 2, height / 2));
    let leaks = (0..width).any(|x| room[0][x] || room[height - 1][x])
        || (0..height).any(|y| room[y][0] || room[y][width - 1]);
    (whole, !leaks)
}

/// A box three cells by three, square and rounded, is one unbroken
/// ring of the text color. (Before, `│` was the font's, short of the
/// row below, and the ring was open; the font's `╭` does not meet a
/// line drawn to the cell's edge.)
#[test]
fn a_box_is_an_unbroken_ring() {
    let boxes = [["┌─┐", "│ │", "└─┘"], ["╭─╮", "│ │", "╰─╯"]];
    on_both_screens(|renderer, size, origin| {
        for rows in boxes {
            let frame = draw(renderer, origin, &rows);
            let corner = |col, row| {
                let [x, y, ..] = cell_rect(renderer, origin, col, row);
                [num::u32_from_f32(x.floor()), num::u32_from_f32(y.floor())]
            };
            let [right, bottom] = corner(3, 3);
            let mask = ink_mask(&frame, corner(0, 0), [right + 1, bottom + 1]);
            let (whole, closed) = is_ring(&mask);
            assert!(whole, "{rows:?} at {size} px: the ring is in pieces");
            assert!(closed, "{rows:?} at {size} px: the ring is open");
        }
    });
}

/// For each pixel along a line of cells (a column of pixels when the
/// line runs across, a row when it runs down), the pixels across it
/// that are `INK` and belong to a cell `mine` says is the line's.
fn line_ink(
    frame: &Frame,
    owners: &Frame,
    pixels: &[(u32, u32)],
    mine: impl Fn((usize, usize)) -> bool,
    runs_across: bool,
) -> BTreeMap<u32, Vec<u32>> {
    let mut ink: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(px, py) in pixels {
        if !owner(owners, px, py).is_some_and(&mine) {
            continue;
        }
        let (along, across) = if runs_across { (px, py) } else { (py, px) };
        let here = ink.entry(along).or_default();
        if frame.pixel(px, py) == rgba(INK) {
            here.push(across);
        }
    }
    ink
}

/// Light, heavy and double lines across a row of cells lie on the
/// same rows of pixels in every cell, and down a column of cells on
/// the same columns in every row: no step and no gap, at a place
/// where no edge is a whole pixel, and at a size (19.25 px) where the
/// cells are 11 and 12 pixels wide by turns. (A build that works out
/// a line's thickness from each cell's own span draws a light line a
/// pixel thick in some cells and two in others.)
#[test]
fn a_line_lies_on_the_same_pixels_in_every_cell() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let across = ["──────────", "━━━━━━━━━━", "══════════"];
    let down = [" │  ┃  ║"; 4];
    for (size, origin) in [(14.0, ONE_X), (19.25, ONE_X), (28.0, TWO_X)] {
        set_font(&mut renderer, size, 1.2);
        let owners = owners(&mut renderer, origin);
        let pixels = region(&renderer, origin, 10, 4);
        let frames = [
            draw(&mut renderer, origin, &across),
            draw(&mut renderer, origin, &down),
        ];
        let lines = (0..across.len()).map(|row| (row, true));
        for (at, runs_across) in lines.chain([1, 4, 7].map(|col| (col, false))) {
            let frame = &frames[usize::from(!runs_across)];
            let mine = |(col, row): (usize, usize)| if runs_across { row } else { col } == at;
            let ink = line_ink(frame, &owners, &pixels, mine, runs_across);
            let Some(first) = ink.values().next() else {
                panic!("{size} px: line {at} has no cells");
            };
            let what = format!("{size} px, line {at} (across: {runs_across})");
            assert!(!first.is_empty(), "{what}: no ink");
            for (along, here) in &ink {
                assert_eq!(here, first, "{what}: at pixel {along}");
            }
        }
    }
}

/// A light line is an eighth of the cell's width thick, rounded, at
/// least a pixel, and a heavy one twice that, in every column of a
/// `─` and every row of a `│`, on a 1x and a 2x screen. (A build that
/// works the thickness out from the cell's height draws every line
/// twice as thick.)
#[test]
fn a_line_is_an_eighth_of_the_cell_thick() {
    on_both_screens(|renderer, size, origin| {
        let owners = owners(renderer, origin);
        let pixels = region(renderer, origin, 2, 2);
        let frame = draw(renderer, origin, &["─━", "│┃"]);
        let width = renderer.cell_metrics().width;
        let light = num::u32_from_f32((width / 8.0).round()).max(1);
        for (cell, runs_across, want) in [
            ((0, 0), true, light),
            ((1, 0), true, 2 * light),
            ((0, 1), false, light),
            ((1, 1), false, 2 * light),
        ] {
            let ink = line_ink(&frame, &owners, &pixels, |at| at == cell, runs_across);
            assert!(
                ink.len() > 5,
                "{size} px: {cell:?} has {} pixels",
                ink.len()
            );
            for (along, here) in &ink {
                let thick = u32::try_from(here.len()).unwrap();
                assert_eq!(thick, want, "{size} px: {cell:?} at pixel {along}");
            }
        }
    });
}

/// The runs of pixels along a line that have ink: how many dashes it
/// shows.
fn dashes(ink: &BTreeMap<u32, Vec<u32>>) -> usize {
    let inked: Vec<bool> = ink.values().map(|across| !across.is_empty()).collect();
    let starts = inked
        .windows(2)
        .filter(|pair| pair == &[false, true])
        .count();
    starts + usize::from(inked.first() == Some(&true))
}

/// A triple dash across a row of ten cells shows thirty dashes with a
/// gap between every two, at 14 px on a 1x screen, where column 7
/// begins at the near tie 67.5009766, as on a 2x screen; a triple dash
/// down a column of four rows shows twelve. (A build that cuts the
/// dashes from the near end runs two into one at the near tie; one
/// that draws a dashed line whole shows one.)
#[test]
fn a_dashed_line_shows_its_dashes() {
    on_both_screens(|renderer, size, origin| {
        let owners = owners(renderer, origin);
        let pixels = region(renderer, origin, 10, 4);
        let frame = draw(renderer, origin, &["┄┄┄┄┄┄┄┄┄┄"]);
        let frame_down = draw(renderer, origin, &[" ┆"; 4]);
        let across = line_ink(&frame, &owners, &pixels, |(_, row)| row == 0, true);
        assert_eq!(dashes(&across), 30, "{size} px, across: {across:?}");
        let down = line_ink(&frame_down, &owners, &pixels, |(col, _)| col == 1, false);
        assert_eq!(dashes(&down), 12, "{size} px, down: {down:?}");
    });
}
