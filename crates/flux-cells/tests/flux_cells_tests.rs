// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_cells::{Ansi, Cell, CellColor, Cursor, CursorShape, Mark, Row};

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

const RED: CellColor = Ansi::Red.color();
const ORANGE: CellColor = CellColor::Rgb {
    red: 255,
    green: 128,
    blue: 0,
};

#[test]
fn a_new_cell_is_in_the_default_colors_and_has_no_mark() {
    let cell = Cell::new('a');
    assert_eq!(cell.foreground(), CellColor::Default);
    assert_eq!(cell.background(), CellColor::Default);
    assert_eq!(CellColor::default(), CellColor::Default);
    assert!(Mark::ALL.iter().all(|mark| !cell.has(*mark)));
}

#[test]
fn a_cell_keeps_each_color_it_is_given_as_the_program_said_it() {
    for color in [
        CellColor::Default,
        RED,
        Ansi::BrightWhite.color(),
        CellColor::Indexed(1),
        CellColor::Indexed(255),
        ORANGE,
    ] {
        let text = Cell::new('a').with_foreground(color);
        assert_eq!(text.foreground(), color);
        assert_eq!(text.background(), CellColor::Default, "{color:?}");
        let behind = Cell::new('a').with_background(color);
        assert_eq!(behind.background(), color);
        assert_eq!(behind.foreground(), CellColor::Default, "{color:?}");
    }
}

// A program that says red by its name and one that says color 1 of
// the 256 leave cells that are equal.
#[test]
fn a_name_of_the_sixteen_is_its_number_of_the_256_and_no_color_of_its_own() {
    for (number, name) in (0..).zip(Ansi::ALL) {
        assert_eq!(name.color(), CellColor::Indexed(number), "{name:?}");
        assert_eq!(CellColor::from(name), name.color(), "{name:?}");
    }
    assert_eq!(
        Cell::new('a').with_foreground(RED),
        Cell::new('a').with_foreground(CellColor::Indexed(1))
    );
}

#[test]
fn each_mark_is_its_own_and_changes_nothing_else_of_the_cell() {
    let plain = Cell::new('a').with_foreground(RED).with_background(ORANGE);
    for mark in Mark::ALL {
        let marked = plain.with(mark);
        for other in Mark::ALL {
            assert_eq!(marked.has(other), other == mark, "{mark:?}, {other:?}");
        }
        assert_eq!(marked.character(), 'a');
        assert_eq!(marked.foreground(), RED);
        assert_eq!(marked.background(), ORANGE);
        assert_eq!(marked.with(mark), marked, "a mark given twice is the mark");
        assert_ne!(marked, plain, "{mark:?}");
    }
    let all = Mark::ALL.iter().fold(plain, |cell, mark| cell.with(*mark));
    assert!(Mark::ALL.iter().all(|mark| all.has(*mark)));
}

#[test]
fn a_cell_says_its_marks_by_name() {
    let cell = Cell::new('a')
        .with(Mark::Dim)
        .with(Mark::Bold)
        .with(Mark::Hidden);
    let said = format!("{cell:?}");
    assert!(said.contains("[Bold, Dim, Hidden]"), "{said}");
}

// A cell is copied for every frame, and later kept for every row a
// person can scroll to.
#[test]
fn a_cell_with_its_colors_and_its_marks_is_sixteen_bytes() {
    assert_eq!(size_of::<Cell>(), 16);
}

#[test]
fn the_sixteen_are_numbered_in_order_with_each_bright_one_eight_after_its_plain_one() {
    let numbers: Vec<u8> = Ansi::ALL.iter().map(|color| color.number()).collect();
    assert_eq!(numbers, (0..16).collect::<Vec<u8>>());
    assert_eq!(Ansi::Red.number() + 8, Ansi::BrightRed.number());
    assert_eq!(Ansi::White.number() + 8, Ansi::BrightWhite.number());
}

#[test]
fn a_space_with_a_background_or_with_its_colors_swapped_is_not_blank() {
    assert!(!Cell::BLANK.with_background(RED).is_blank());
    assert!(
        !Cell::BLANK
            .with_background(CellColor::Indexed(0))
            .is_blank()
    );
    assert!(!Cell::BLANK.with(Mark::Inverse).is_blank());
    let swapped = Cell::BLANK.with_foreground(RED).with(Mark::Inverse);
    assert!(!swapped.is_blank());
}

// None of these shows on a space.
#[test]
fn a_space_with_a_foreground_or_any_other_mark_is_still_blank() {
    assert!(Cell::BLANK.with_foreground(RED).is_blank());
    for mark in [Mark::Bold, Mark::Italic, Mark::Dim, Mark::Hidden] {
        assert!(Cell::BLANK.with(mark).is_blank(), "{mark:?}");
    }
}

// Hidden text is still there, to be copied.
#[test]
fn a_hidden_character_is_not_blank() {
    assert!(!Cell::new('a').with(Mark::Hidden).is_blank());
}

#[test]
fn a_cell_shows_its_character_unless_it_is_a_space_or_hidden() {
    assert!(Cell::new('a').shows_its_character());
    assert!(!Cell::BLANK.shows_its_character());
    assert!(!Cell::BLANK.with_background(RED).shows_its_character());
    for mark in Mark::ALL {
        let marked = Cell::new('a').with(mark);
        assert_eq!(
            marked.shows_its_character(),
            mark != Mark::Hidden,
            "{mark:?}"
        );
        assert!(!Cell::BLANK.with(mark).shows_its_character(), "{mark:?}");
    }
}

#[test]
fn a_trimmed_row_ends_at_its_last_cell_that_is_not_blank() {
    let cells = [
        Cell::new('l'),
        Cell::BLANK,
        Cell::new('s'),
        Cell::BLANK,
        Cell::BLANK,
    ];
    assert_eq!(Row::trimmed(&cells).cells(), &cells[..3]);
    assert_eq!(Row::trimmed(&[Cell::BLANK; 4]), Row::default());
    assert_eq!(Row::trimmed(&[]), Row::default());
}

// A status line's bar runs to the screen's edge in blank cells.
#[test]
fn a_trimmed_row_keeps_a_colored_blank_at_its_end_and_the_blanks_before_it() {
    let bar = Cell::BLANK.with_background(RED);
    let cells = [Cell::new('a'), Cell::BLANK, bar, bar, Cell::BLANK];
    assert_eq!(Row::trimmed(&cells).cells(), &cells[..4]);
    let swapped = [
        Cell::BLANK,
        Cell::BLANK.with(Mark::Inverse),
        Cell::BLANK.with(Mark::Bold),
    ];
    assert_eq!(Row::trimmed(&swapped).cells(), &swapped[..2]);
}

#[test]
fn a_new_cursor_is_at_its_place_shown_and_has_no_shape_asked_for() {
    let cursor = Cursor::at(7, 3);
    assert_eq!((cursor.column(), cursor.row()), (7, 3));
    assert!(cursor.shown());
    assert_eq!(cursor.asked(), None);
}

#[test]
fn a_hidden_cursor_keeps_its_place_and_the_shape_asked_for() {
    let cursor = Cursor::at(79, 23).asking(CursorShape::Bar).hidden();
    assert!(!cursor.shown());
    assert_eq!((cursor.column(), cursor.row()), (79, 23));
    assert_eq!(cursor.asked(), Some(CursorShape::Bar));
    assert_ne!(cursor, Cursor::at(79, 23).asking(CursorShape::Bar));
}

#[test]
fn a_cursor_keeps_the_last_shape_it_was_asked_for() {
    for shape in [CursorShape::Block, CursorShape::Underline, CursorShape::Bar] {
        assert_eq!(Cursor::at(0, 0).asking(shape).asked(), Some(shape));
    }
    let twice = Cursor::at(0, 0)
        .asking(CursorShape::Block)
        .asking(CursorShape::Underline);
    assert_eq!(twice.asked(), Some(CursorShape::Underline));
}

#[test]
fn two_cursors_are_equal_only_at_one_place() {
    assert_eq!(Cursor::at(4, 2), Cursor::at(4, 2));
    assert_ne!(Cursor::at(4, 2), Cursor::at(5, 2));
    assert_ne!(Cursor::at(4, 2), Cursor::at(4, 3));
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
