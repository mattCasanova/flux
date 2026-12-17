//! The colors of characters drawn by rule: a shade's share of the
//! text color, and the tint of a selection or a search match laid
//! over the text color as over the background.

use super::super::cells::{INK, PAPER, cell, dimmed, paper_grid};
use super::super::pixels::close;
use super::{ONE_X, capture, owner, owners, region, renderer, rgba, set_font};
use flux_renderer::Frame;
use flux_types::{CellFlags, Color, ResolvedTheme, tinted};

/// `share` of `text` laid over `behind`: what a shade is drawn in.
fn shade(text: Color, behind: Color, share: f32) -> Color {
    let mix = |a: f32, b: f32| a * share + b * (1.0 - share);
    Color::new(
        mix(text.r, behind.r),
        mix(text.g, behind.g),
        mix(text.b, behind.b),
        1.0,
    )
}

/// Every pixel each cell of `cases` owns in `owners` is its color in
/// `frame`, to a step, and each cell has more than 100 of them.
#[cfg(test)]
fn assert_cells(
    frame: &Frame,
    owners: &Frame,
    pixels: &[(u32, u32)],
    cases: &[((usize, usize), Color)],
) {
    let mut seen = vec![0; cases.len()];
    for &(px, py) in pixels {
        let here = owner(owners, px, py);
        for (count, &(cell, want)) in seen.iter_mut().zip(cases) {
            if here == Some(cell) {
                let got = frame.pixel(px, py);
                assert!(
                    close(got, rgba(want)),
                    "{cell:?}: ({px}, {py}) is {got:?}, not {:?}",
                    rgba(want)
                );
                *count += 1;
            }
        }
    }
    assert!(
        seen.iter().all(|&count| count > 100),
        "pixels read: {seen:?}"
    );
}

/// A shade is one flat color over every pixel of its cell: its share
/// of the text color mixed with the cell's background. A dim shade
/// mixes the dimmed text color. (A build that draws a shade as a full
/// block fails; so does the font's pattern.)
#[test]
fn a_shade_is_its_share_of_the_text_over_the_background() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    set_font(&mut renderer, 20.0, 1.2);
    let owners = owners(&mut renderer, ONE_X);
    let mut grid = paper_grid();
    for (col, character) in [(1, '░'), (3, '▒'), (5, '▓')] {
        grid.set(0, col, cell(character, CellFlags::empty()));
    }
    grid.set(1, 1, cell('▒', CellFlags::DIM));
    let frame = capture(&mut renderer, &grid, ONE_X);
    let cases = [
        ((1, 0), shade(INK, PAPER, 0.25)),
        ((3, 0), shade(INK, PAPER, 0.5)),
        ((5, 0), shade(INK, PAPER, 0.75)),
        ((1, 1), shade(dimmed(INK, PAPER), PAPER, 0.5)),
    ];
    let pixels = region(&renderer, ONE_X, 6, 2);
    assert_cells(&frame, &owners, &pixels, &cases);
}

/// A selected or matched character drawn by rule takes its cell's
/// tint over its text color, as the background takes it over its own
/// color. A selected `█` is the selection laid over the text color:
/// not the plain text color, which would hide the selection, and not
/// the selected background. So for a search match and the match in
/// focus; a selected `░` is its share of the tinted text color over
/// the tinted background; a plain `█` stays the text color. (A build
/// that leaves the ink untinted fails, and so does one that hands a
/// shade the cell's own background in place of the tinted one.)
#[test]
fn a_selected_shape_takes_the_tint() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    set_font(&mut renderer, 20.0, 1.2);
    let owners = owners(&mut renderer, ONE_X);
    let match_focus = CellFlags::SEARCH_MATCH | CellFlags::SEARCH_FOCUS;
    let drawn = [
        ((1, 0), '█', CellFlags::SELECTION),
        ((3, 0), '█', CellFlags::SEARCH_MATCH),
        ((5, 0), '█', match_focus),
        ((7, 0), '█', CellFlags::empty()),
        ((1, 1), '░', CellFlags::SELECTION),
        ((3, 1), ' ', CellFlags::SELECTION),
    ];
    let mut grid = paper_grid();
    for ((col, row), character, flags) in drawn {
        grid.set(row, col, cell(character, flags));
    }
    let frame = capture(&mut renderer, &grid, ONE_X);
    let ui = ResolvedTheme::default().ui;
    let selected = tinted(INK, ui.selection);
    let behind = tinted(PAPER, ui.selection);
    assert_ne!(
        rgba(selected),
        rgba(INK),
        "the selection shows on the text color"
    );
    assert_ne!(
        rgba(selected),
        rgba(behind),
        "the selected text is not its background"
    );
    let cases = [
        ((1, 0), selected),
        ((3, 0), tinted(INK, ui.search_match)),
        ((5, 0), tinted(INK, ui.search_focus)),
        ((7, 0), INK),
        ((1, 1), shade(selected, behind, 0.25)),
        ((3, 1), behind),
    ];
    let pixels = region(&renderer, ONE_X, 8, 2);
    assert_cells(&frame, &owners, &pixels, &cases);
}
