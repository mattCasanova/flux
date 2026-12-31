// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::iter;

use flux_cells::{
    Ansi, Cell, CellColor, CellKind, Cursor, CursorShape, Mark, Row, RowText, Style, Underline,
    columns_of, is_whole,
};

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
fn a_row_ends_its_line_unless_it_is_made_as_one_that_wraps() {
    let cells = vec![Cell::new('l'), Cell::new('s')];
    assert!(!Row::new(cells.clone()).wraps());
    assert!(!Row::trimmed(&cells).wraps());
    assert!(!Row::from("ls").wraps());
    assert!(!Row::default().wraps());
    assert!(Row::new(cells).wrapping().wraps());
}

// A blank at the end of a row that wraps is a space of its line,
// between what this row holds of it and what the next does.
#[test]
fn a_row_that_wraps_keeps_every_cell_and_one_that_is_trimmed_loses_its_blanks() {
    let cells = vec![Cell::new('a'), Cell::BLANK, Cell::BLANK];
    assert_eq!(Row::new(cells.clone()).wrapping().cells(), cells);
    assert_eq!(Row::trimmed(&cells).cells(), [Cell::new('a')]);
}

#[test]
fn a_row_that_wraps_is_not_the_row_of_the_same_cells_that_ends_its_line() {
    let cells = vec![Cell::new('a')];
    assert_ne!(Row::new(cells.clone()).wrapping(), Row::new(cells));
}

// The blank after a wide character is half of that character, so a
// row that ends in one keeps both cells, in whatever color.
#[test]
fn a_trimmed_row_keeps_the_spacer_of_the_wide_character_it_ends_in() {
    let wide = Cell::new('\u{6f22}').of_kind(CellKind::Wide);
    let spacer = Cell::BLANK.of_kind(CellKind::WideSpacer);
    assert_eq!(
        Row::trimmed(&[Cell::new('a'), wide, spacer, Cell::BLANK, Cell::BLANK]).cells(),
        [Cell::new('a'), wide, spacer]
    );
    let red = spacer.with_background(RED);
    assert_eq!(
        Row::trimmed(&[wide.with_background(RED), red, Cell::BLANK]).cells(),
        [wide.with_background(RED), red]
    );
    assert_eq!(Row::trimmed(&[wide, spacer]).cells(), [wide, spacer]);
}

#[test]
fn a_wide_character_is_whole_only_with_its_own_second_cell_after_it() {
    let wide = Cell::new('\u{6f22}').of_kind(CellKind::Wide);
    let spacer = Cell::BLANK.of_kind(CellKind::WideSpacer);
    let edge = Cell::BLANK.of_kind(CellKind::EdgeSpacer);
    assert!(is_whole(&[wide, spacer]));
    assert!(is_whole(&[wide, spacer, Cell::new('a')]));
    for cut in [
        &[][..],
        &[wide],
        &[wide, Cell::BLANK],
        &[wide, edge],
        &[wide, wide, spacer],
        &[spacer, wide, spacer],
        &[Cell::new('a'), spacer],
    ] {
        assert!(!is_whole(cut), "{cut:?}");
    }
}

// A whole one at 1 and 2; one at 3 whose second cell was erased; a
// spacer at 6 that is no wide character's; a whole one at 7 and 8;
// and the blank at the row's edge.
#[test]
fn a_wide_character_s_columns_are_both_of_its_own_from_either() {
    let wide = Cell::new('\u{6f22}').of_kind(CellKind::Wide);
    let spacer = Cell::BLANK.of_kind(CellKind::WideSpacer);
    let edge = Cell::BLANK.of_kind(CellKind::EdgeSpacer);
    let x = Cell::new('x');
    let row = [
        x,
        wide,
        spacer,
        wide,
        Cell::BLANK,
        x,
        spacer,
        wide,
        spacer,
        edge,
    ];
    let columns: Vec<_> = (0..11).map(|column| columns_of(&row, column)).collect();
    assert_eq!(
        columns,
        [
            0..1,
            1..3,
            1..3,
            3..4,
            4..5,
            5..6,
            6..7,
            7..9,
            7..9,
            9..10,
            10..11
        ]
    );
    assert_eq!(columns_of(&[], 5), 5..6, "a row with nothing written");
}

// Only the one that follows what was written: a spacer further on,
// which no screen makes, is a blank as any other.
#[test]
fn a_spacer_that_follows_nothing_written_is_trimmed() {
    let spacer = Cell::BLANK.of_kind(CellKind::WideSpacer);
    assert_eq!(Row::trimmed(&[spacer]).cells(), []);
    assert_eq!(
        Row::trimmed(&[Cell::new('a'), Cell::BLANK, spacer]).cells(),
        [Cell::new('a')]
    );
    let edge = Cell::BLANK.of_kind(CellKind::EdgeSpacer);
    assert_eq!(
        Row::trimmed(&[Cell::new('a'), edge]).cells(),
        [Cell::new('a')]
    );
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

// A cell has one line under it or none: a kind given takes the
// place of the one before, and is neither a mark nor a color.
#[test]
fn a_line_under_a_cell_is_of_one_kind_and_changes_nothing_else_of_it() {
    let plain = Cell::new('a')
        .with_foreground(RED)
        .with_background(ORANGE)
        .with(Mark::Bold);
    assert_eq!(plain.underline(), None);
    for kind in Underline::ALL {
        let under = plain.with_underline(kind);
        assert_eq!(under.underline(), Some(kind));
        assert_eq!(under.style().underline(), Some(kind));
        assert_eq!(under.character(), 'a');
        assert_eq!(under.foreground(), RED);
        assert_eq!(under.background(), ORANGE);
        for mark in Mark::ALL {
            assert_eq!(under.has(mark), mark == Mark::Bold, "{kind:?}, {mark:?}");
        }
        assert_ne!(under, plain, "{kind:?}");
        assert_eq!(plain.styled(under.style()), under, "{kind:?}");
        for other in Underline::ALL {
            assert_eq!(
                under.with_underline(other).underline(),
                Some(other),
                "{kind:?}, then {other:?}"
            );
        }
    }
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

const KINDS: [CellKind; 4] = [
    CellKind::Ordinary,
    CellKind::Wide,
    CellKind::WideSpacer,
    CellKind::EdgeSpacer,
];

#[test]
fn a_new_cell_is_an_ordinary_one() {
    assert_eq!(Cell::new('a').kind(), CellKind::Ordinary);
    assert_eq!(Cell::BLANK.kind(), CellKind::Ordinary);
    assert_eq!(CellKind::default(), CellKind::Ordinary);
}

#[test]
fn a_cell_keeps_the_kind_it_is_given_and_all_else_it_had() {
    let written = Cell::new('\u{6f22}')
        .with_foreground(RED)
        .with_background(ORANGE)
        .with(Mark::Bold);
    for kind in KINDS {
        let cell = written.of_kind(kind);
        assert_eq!(cell.kind(), kind);
        assert_eq!(cell.character(), '\u{6f22}');
        assert_eq!(cell.foreground(), RED);
        assert_eq!(cell.background(), ORANGE);
        assert!(cell.has(Mark::Bold), "{kind:?}");
        assert_eq!(cell.of_kind(CellKind::Ordinary), written, "{kind:?}");
    }
}

#[test]
fn two_cells_of_two_kinds_are_not_equal() {
    for (index, kind) in KINDS.iter().enumerate() {
        for other in &KINDS[index + 1..] {
            assert_ne!(Cell::BLANK.of_kind(*kind), Cell::BLANK.of_kind(*other));
        }
    }
}

// A spacer is drawn as the space it holds, so nothing that asks a
// cell whether it is blank or draws its character sees its kind.
#[test]
fn a_spacer_is_as_blank_as_the_space_it_holds() {
    for kind in [CellKind::WideSpacer, CellKind::EdgeSpacer] {
        let spacer = Cell::BLANK.of_kind(kind);
        assert!(spacer.is_blank(), "{kind:?}");
        assert!(!spacer.shows_its_character(), "{kind:?}");
        assert!(!spacer.with_background(RED).is_blank(), "{kind:?}");
    }
    let wide = Cell::new('\u{6f22}').of_kind(CellKind::Wide);
    assert!(!wide.is_blank());
    assert!(wide.shows_its_character());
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

// A line under a gap between words, or through it, is drawn as it
// is under the words: a row that ends in such spaces keeps them.
#[test]
fn a_space_with_a_line_under_it_or_through_it_is_not_blank() {
    assert!(!Cell::BLANK.with(Mark::Struck).is_blank());
    for kind in Underline::ALL {
        assert!(!Cell::BLANK.with_underline(kind).is_blank(), "{kind:?}");
    }
    let row = Row::trimmed(&[
        Cell::new('a'),
        Cell::BLANK.with_underline(Underline::Single),
        Cell::BLANK,
    ]);
    assert_eq!(row.cells().len(), 2);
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

#[test]
fn a_cursor_on_another_row_is_as_it_was_but_for_its_row() {
    let cursor = Cursor::at(7, 3).asking(CursorShape::Bar).hidden();
    let lower = cursor.on_row(12);
    assert_eq!((lower.column(), lower.row()), (7, 12));
    assert!(!lower.shown());
    assert_eq!(lower.asked(), Some(CursorShape::Bar));
    assert_eq!(lower.on_row(3), cursor);
}

#[test]
fn a_cells_style_is_its_colors_and_its_marks_and_nothing_else_of_it() {
    let red = CellColor::from(Ansi::Red);
    let cell = Cell::new('a')
        .with_foreground(red)
        .with_background(CellColor::Indexed(200))
        .with(Mark::Bold)
        .of_kind(CellKind::Wide);
    let style = cell.style();
    assert_eq!(style.foreground(), red);
    assert_eq!(style.background(), CellColor::Indexed(200));
    assert!(style.has(Mark::Bold));
    assert!(!style.has(Mark::Italic));
    assert_eq!(Cell::new('z').style(), Style::default());
    assert_eq!(Cell::new('a').of_kind(CellKind::Wide).styled(style), cell);
    assert_eq!(
        cell.styled(Style::default()),
        Cell::new('a').of_kind(CellKind::Wide)
    );
}

fn red() -> Style {
    Cell::BLANK.with_foreground(Ansi::Red.color()).style()
}

#[test]
fn a_row_given_as_text_holds_its_characters_and_a_run_for_each_look() {
    let mut row = RowText::with_room(6);
    row.push(['b', 'a'].into_iter(), Style::default());
    row.push(['é', 'x', 'y'].into_iter(), red());
    row.push(iter::once('z'), Style::default());
    assert_eq!(row.text(), "baéxyz");
    let runs: Vec<(usize, Style)> = row
        .runs()
        .iter()
        .map(|run| (run.characters(), run.style()))
        .collect();
    assert_eq!(
        runs,
        [(2, Style::default()), (3, red()), (1, Style::default())],
        "a run counts characters, not bytes"
    );
}

// So a row is said one way, whatever pieces it was given in.
#[test]
fn characters_that_look_like_the_run_before_them_go_on_with_it() {
    let mut in_pieces = RowText::with_room(4);
    in_pieces.push(iter::once('a'), red());
    in_pieces.push(['b', 'c'].into_iter(), red());
    in_pieces.push(iter::empty(), Style::default());
    in_pieces.push(iter::once('d'), red());
    let mut at_once = RowText::with_room(4);
    at_once.push(['a', 'b', 'c', 'd'].into_iter(), red());
    assert_eq!(in_pieces.runs().len(), 1, "and no characters are no run");
    assert_eq!(in_pieces, at_once);
    assert_eq!(RowText::with_room(9).runs(), []);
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
