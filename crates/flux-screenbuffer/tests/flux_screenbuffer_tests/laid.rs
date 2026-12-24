use flux_cells::{Cell, CellKind};
use flux_screenbuffer::cells_of;

fn kinds(text: &str) -> Vec<(char, CellKind)> {
    let cells = cells_of(text);
    cells
        .iter()
        .map(|cell| (cell.character(), cell.kind()))
        .collect()
}

#[test]
fn a_line_has_a_cell_for_each_column_it_takes_with_the_blanks_at_its_end() {
    let (one, wide, second) = (CellKind::Ordinary, CellKind::Wide, CellKind::WideSpacer);
    assert_eq!(cells_of(""), []);
    assert_eq!(cells_of("  "), [Cell::BLANK; 2]);
    assert_eq!(kinds("a "), [('a', one), (' ', one)]);
    let han = [('\u{6f22}', wide), (' ', second)];
    assert_eq!(kinds("a\u{6f22}"), [&[('a', one)][..], &han].concat());
    // It combines with the letter before it.
    assert_eq!(kinds("e\u{301}x"), [('e', one), ('x', one)]);
    let long = cells_of(&"\u{6f22}".repeat(1_000));
    assert_eq!(long.len(), 2_000);
}
