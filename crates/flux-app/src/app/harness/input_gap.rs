//! The output runs down to the input box: what whole rows leave over
//! goes above them, and the box is sized in the UI's measures, so the
//! last row of output ends at the box's top line.

use flux_types::CellPos;

use super::block_menu::ran;
use super::test_app::TestApp;

/// At the tail, the last row of output ends within two pixels of the
/// input box's top line, at any size of window. Wrong builds: the rows
/// from the pane's top, what they leave over between them and the box;
/// the line half a row into the box.
#[test]
fn the_last_row_of_output_ends_at_the_input_boxs_top_line() {
    for height in [700, 713, 731] {
        let Some(mut t) = TestApp::new() else { return };
        t.app.handle_resize(1200, height);
        ran(&mut t, 0, "echo one", &["one", "two"]);
        t.app.update_display();
        let last = t.row_of("two");
        let pane = t.app.term.mux.focused_pane().unwrap();
        let (id, viewport) = (pane.id, pane.viewport);
        let bar = t.app.view.renderer.as_ref().unwrap().input_bar_measure();
        let line = viewport.y + viewport.height - bar.height(1) + bar.top_rule();
        let cell = CellPos { row: last, col: 0 };
        let rect = t
            .app
            .cell_rect_in(id, cell, false)
            .expect("the row is on screen");
        let gap = line - (rect.y + rect.height);
        assert!(
            (0.0..=2.0).contains(&gap),
            "{height} high: {gap} px from the output to the line"
        );
    }
}
