//! The headings Flux draws over blocks: a thin line across the pane at
//! the top of each heading's row, red over a block that failed.

use super::cells::{PAPER, heading_look, paper_grid, view};
use super::pixels::{assert_pixel, bounds_of, close, menlo, renderer, renderer_at, rgba};
use flux_renderer::{Frame, PaneView};
use flux_types::{Color, Gap, Heading, ResolvedTheme, StickyHeader, num};

const LINE: Color = Color::new(0.0, 0.5, 1.0, 1.0);
const FAILED: Color = Color::new(1.0, 0.0, 1.0, 1.0);

/// The view of [`view`], its lines in `LINE` and `FAILED`.
const fn lined() -> PaneView {
    let mut look = heading_look();
    look.line = LINE;
    look.failed = FAILED;
    PaneView {
        headings: look,
        ..view(false)
    }
}

#[test]
fn a_line_runs_over_each_heading_red_over_a_failed_block() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let metrics = renderer.cell_metrics();
    let mut grid = paper_grid();
    grid.headings = vec![
        Heading {
            row: 1,
            folder: Some("~/x".into()),
            ..Heading::default()
        },
        Heading {
            row: 3,
            failed: Some(1),
            ..Heading::default()
        },
    ];
    renderer.set_pane_grid(1, &grid, lined());
    let frame = renderer.capture().unwrap();
    // Right of any heading's text, at each row's top and just under it.
    let x = 9.5 * metrics.width;
    for row in 0..4 {
        let top = num::f32_from_usize(row) * metrics.height;
        let (over, what) = match row {
            1 => (LINE, "the line over the block"),
            3 => (FAILED, "the red line over the failed block"),
            _ => (PAPER, "no line over a row with no heading"),
        };
        assert_pixel(&frame, x, top + 0.5, over, what);
        assert_pixel(&frame, x, top + 3.5, PAPER, "a thin line");
    }
}

/// The input box's rules: under a pinned heading too.
const RULE: Color = Color::new(1.0, 1.0, 0.0, 1.0);

/// A pane of [`paper_grid`] whose block Flux heads is pinned to its
/// top (its rows put in the grid by the terminal), pushed up `lift`
/// rows, with the next block's heading on `next` and the band `gap`;
/// drawn, and where its rows start and its cells' width.
#[cfg(test)]
fn pinned(lift: usize, next: Option<usize>, gap: Gap) -> Option<(Frame, f32, f32)> {
    let mut renderer = renderer()?;
    let mut ui = ResolvedTheme::default().ui;
    ui.input_rule = RULE;
    renderer.set_ui_theme(ui);
    let metrics = renderer.cell_metrics();
    let mut grid = paper_grid();
    grid.gap = gap;
    grid.headings = next
        .map(|row| Heading {
            row,
            ..Heading::default()
        })
        .into_iter()
        .collect();
    grid.sticky_header = Some(StickyHeader {
        command: "ls".into(),
        failed: false,
        running: false,
        dots: false,
        heading: Some(Heading::default()),
        lift,
    });
    renderer.set_pane_grid(1, &grid, lined());
    let frame = renderer.capture().unwrap();
    Some((frame, metrics.height, metrics.width))
}

/// Pinned whole, the heading and the command are the grid's top two
/// rows, drawn as any rows are, with a rule under them; the rows under
/// it are as they were. Wrong builds: the pinned rows painted over;
/// no rule.
#[test]
fn a_pinned_heading_has_a_rule_under_its_rows() {
    let Some((frame, cell_h, cell_w)) = pinned(0, None, Gap::NONE) else {
        return;
    };
    let x = 9.5 * cell_w;
    assert_pixel(&frame, x, cell_h * 0.5, PAPER, "the first row, the grid's");
    assert_pixel(&frame, x, cell_h * 1.5, PAPER, "the second row, the grid's");
    assert_pixel(&frame, x, cell_h * 2.0 - 0.5, RULE, "the rule under it");
    assert_pixel(&frame, x, cell_h * 2.5, PAPER, "the third row as it was");
}

/// Pushed up a row by the next block's heading under it, only the
/// command is left; the next heading's line stands for the rule.
/// Wrong build: a rule drawn over the next heading's line.
#[test]
fn the_next_heading_under_a_pinned_one_stands_for_its_rule() {
    let Some((frame, cell_h, cell_w)) = pinned(1, Some(1), Gap::NONE) else {
        return;
    };
    let x = 9.5 * cell_w;
    assert_pixel(&frame, x, cell_h - 0.5, PAPER, "no rule over the next line");
    assert_pixel(&frame, x, cell_h + 0.5, LINE, "the next block's line");
    assert_pixel(&frame, x, cell_h * 1.5, PAPER, "the next heading's row");
}

/// Pushed up a row by the band under it, only the command is left,
/// with the rule at its foot; the next heading, after the band, has
/// its line there. Wrong builds: the rule at the band's foot; none,
/// the next heading taken to be against it.
#[test]
fn a_pinned_command_over_the_band_has_its_rule_at_its_foot() {
    let gap = Gap { at: 1, rows: 2 };
    let Some((frame, cell_h, cell_w)) = pinned(1, Some(1), gap) else {
        return;
    };
    let x = 9.5 * cell_w;
    let band = ResolvedTheme::default().background;
    assert_pixel(&frame, x, cell_h - 0.5, RULE, "the rule under the command");
    assert_pixel(
        &frame,
        x,
        cell_h * 3.0 - 0.5,
        band,
        "none at the band's foot",
    );
    assert_pixel(&frame, x, cell_h * 3.0 + 0.5, LINE, "the next block's line");
}

/// The hovered block's dots.
const DOTS: Color = Color::new(0.0, 1.0, 0.0, 1.0);

/// The hovered block's dots are an icon at the end of the row the grid
/// names, on a screen of two pixels to the point: three round dots one
/// over another, upright, all in that row, standing 6 points in from
/// the block's right edge, whatever the cell under them.
#[test]
fn a_blocks_dots_are_three_upright_dots_in_from_its_edge() {
    let Some(mut renderer) = renderer_at(menlo(40.0), 2.0) else {
        return;
    };
    let metrics = renderer.cell_metrics();
    let mut grid = paper_grid();
    grid.dots = Some(1);
    let mut view = lined();
    view.headings.dots = DOTS;
    renderer.set_pane_grid(1, &grid, view);
    let frame = renderer.capture().unwrap();
    let bounds = bounds_of(&frame, DOTS).expect("the dots");
    let [x0, y0, x1, y1] = <[u32; 4]>::from(bounds).map(num::f32_from_u32);
    let right = 10.0 * metrics.width;
    let inset = right - (x1 + 1.0);
    assert!(
        (11.0..=13.0).contains(&inset),
        "12 px in from the edge: {inset}"
    );
    assert!(x1 - x0 < 6.0, "one dot wide: {x0} to {x1}");
    let row = (metrics.height, 2.0 * metrics.height);
    assert!(y0 > row.0 && y1 < row.1, "in row 1 ({row:?}): {y0} to {y1}");
    // Down the middle of the dots: three runs of their color, upright
    // (one over another, the middle one centred between the others).
    let middle = num::u32_from_f32(f32::midpoint(x0, x1));
    let on: Vec<bool> = (num::u32_from_f32(y0)..=num::u32_from_f32(y1))
        .map(|y| close(frame.pixel(middle, y), rgba(DOTS)))
        .collect();
    let runs = on.windows(2).filter(|pair| pair[1] && !pair[0]).count() + usize::from(on[0]);
    assert_eq!(runs, 3, "three dots: {on:?}");
}
