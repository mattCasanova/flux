//! The headings Flux draws over blocks: a thin line across the pane at
//! the top of each heading's row, red over a block that failed.

use super::cells::{PAPER, heading_look, paper_grid, view};
use super::pixels::{assert_pixel, renderer};
use flux_renderer::PaneView;
use flux_types::{Color, Heading, num};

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
