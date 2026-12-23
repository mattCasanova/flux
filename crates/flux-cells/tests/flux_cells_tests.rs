// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_cells::{Cell, Row};

#[test]
fn a_cell_holds_the_character_it_was_made_with() {
    assert_eq!(Cell::new('q').character(), 'q');
    assert_eq!(Cell::new('é').character(), 'é');
}

#[test]
fn a_space_is_a_blank_cell_and_no_other_character_is() {
    assert!(Cell::BLANK.is_blank());
    assert!(Cell::new(' ').is_blank());
    assert_eq!(Cell::new(' '), Cell::BLANK);
    for written in ['a', '0', '-', '\u{a0}', '\t'] {
        assert!(!Cell::new(written).is_blank(), "{written:?}");
    }
}

#[test]
fn a_row_keeps_its_cells_in_the_order_given() {
    let cells = vec![Cell::new('l'), Cell::BLANK, Cell::new('s')];
    assert_eq!(Row::new(cells.clone()).cells(), cells);
}

#[test]
fn a_row_from_text_has_a_cell_for_each_character() {
    let row = Row::from("ls -é");
    let written: String = row.cells().iter().map(|cell| cell.character()).collect();
    assert_eq!(written, "ls -é");
    assert_eq!(row.cells().len(), 5, "a character, not a byte, is a cell");
}

#[test]
fn a_row_of_no_text_has_no_cells() {
    assert_eq!(Row::from("").cells(), []);
    assert_eq!(Row::from(""), Row::default());
}

// The screen, the blocks and the views all name this crate so that
// none of them names another: it must name none of them back, nor
// anything that draws or runs.
#[test]
fn styled_text_names_no_window_gpu_view_or_engine_crate() {
    let manifest = include_str!("../Cargo.toml");
    for banned in [
        "winit",
        "wgpu",
        "flux-renderer",
        "flux-window",
        "flux-drawlist",
        "flux-views",
        "flux-engine",
        "flux-mux",
        "flux-paneframe",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-cells must not depend on {banned}: it is text, and knows nothing of what shows it"
        );
    }
}
