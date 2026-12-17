//! The first notch of the wheel after a `clear`: the view slides down
//! a row, the empty band over the kept block with it. It never jumps.

use flux_types::CellPos;
use winit::event::MouseScrollDelta;

use super::block_menu::{ran, shell_prints};
use super::rerun::submit;
use super::test_app::TestApp;

/// The top of the row of the focused pane's view that starts with
/// `start`, in pixels, as drawn.
fn top_of(t: &mut TestApp, start: &str) -> f32 {
    t.app.update_display();
    let row = t.row_of(start);
    let id = t.app.term.mux.focused_pane().unwrap().id;
    let cell = CellPos { row, col: 0 };
    t.app
        .cell_rect_in(id, cell, false)
        .expect("the row is on screen")
        .y
}

/// Thirty rows of output, then `clear` (as macOS sends it) printing
/// two rows after: the kept block sits on the input box. One notch
/// up moves its rows down exactly one row. Wrong build: the band
/// dropped once scrolled, the block leapt from the box to the top.
#[test]
fn a_notch_after_a_clear_moves_the_view_down_one_row() {
    let Some(mut t) = TestApp::new() else { return };
    let lines: Vec<String> = (0..30).map(|i| format!("line {i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    ran(&mut t, 0, "seq", &lines);
    submit(&mut t, "clear");
    shell_prints(&mut t, 0, "clear", &["\x1b[3J\x1b[H\x1b[2Ja", "b"]);
    let tail = top_of(&mut t, "a");
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    t.move_to(
        f64::from(pane.x + pane.width / 2.0),
        f64::from(pane.y + pane.height / 2.0),
    );
    t.app.on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    let cell_h = t.app.view.renderer.as_ref().unwrap().cell_metrics().height;
    let moved = top_of(&mut t, "a") - tail;
    assert!(
        (moved - cell_h).abs() < 0.5,
        "moved {moved} px, a row is {cell_h}"
    );
    assert_eq!(t.row_of("line 29"), 0, "the row before it in at the top");
}
