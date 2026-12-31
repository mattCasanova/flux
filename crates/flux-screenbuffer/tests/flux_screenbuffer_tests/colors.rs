use flux_cells::{Ansi, Cell, CellColor, CellKind, Mark, Underline};
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{happened, screen};

const RED: CellColor = Ansi::Red.color();
const BLUE: CellColor = Ansi::Blue.color();

const fn rgb(red: u8, green: u8, blue: u8) -> CellColor {
    CellColor::Rgb { red, green, blue }
}

fn fed(bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(20, 3);
    assert_eq!(happened(&mut screen, bytes), []);
    screen
}

// The first cell of the screen after `sgr` and a letter.
fn styled(sgr: &str) -> Cell {
    let screen = fed(format!("\x1b[{sgr}mx").as_bytes());
    let cell = screen.rows()[0].cells()[0];
    assert_eq!(cell.character(), 'x', "{sgr}");
    cell
}

fn marks(cell: Cell) -> Vec<Mark> {
    Mark::ALL
        .into_iter()
        .filter(|mark| cell.has(*mark))
        .collect()
}

#[test]
fn text_a_program_has_not_colored_is_a_plain_cell() {
    assert_eq!(styled(""), Cell::new('x'));
    assert_eq!(styled("0"), Cell::new('x'));
}

// By its name or by its number, a color of the first sixteen is one
// color: `CSI 31 m` and `CSI 38 ; 5 ; 1 m` leave equal cells.
#[test]
fn the_eight_colors_and_the_bright_eight_are_the_first_sixteen_as_text_and_behind_it() {
    for (number, color) in (0_u8..8).zip(Ansi::ALL) {
        let text = styled(&(30 + number).to_string());
        assert_eq!(text.foreground(), CellColor::Indexed(number));
        assert_eq!(text.foreground(), color.color());
        assert_eq!(text.background(), CellColor::Default, "{color:?}");
        assert_eq!(text, styled(&format!("38;5;{number}")), "{color:?}");
        let behind = styled(&(40 + number).to_string());
        assert_eq!(behind.background(), CellColor::Indexed(number));
        assert_eq!(behind.foreground(), CellColor::Default, "{color:?}");
        assert_eq!(behind, styled(&format!("48;5;{number}")), "{color:?}");
    }
    for (number, color) in (0_u8..8).zip(Ansi::ALL.into_iter().skip(8)) {
        let text = styled(&(90 + number).to_string());
        assert_eq!(text.foreground(), CellColor::Indexed(8 + number));
        assert_eq!(text.foreground(), color.color());
        let behind = styled(&(100 + number).to_string());
        assert_eq!(behind.background(), CellColor::Indexed(8 + number));
    }
    assert_eq!(styled("91").foreground(), Ansi::BrightRed.color());
    assert_eq!(styled("107").background(), Ansi::BrightWhite.color());
}

#[test]
fn one_of_the_256_is_its_number_as_text_and_behind_it() {
    for number in [0, 1, 7, 8, 15, 16, 231, 232, 255] {
        let text = styled(&format!("38;5;{number}"));
        assert_eq!(text.foreground(), CellColor::Indexed(number));
        assert_eq!(text.background(), CellColor::Default, "{number}");
        let behind = styled(&format!("48;5;{number}"));
        assert_eq!(behind.background(), CellColor::Indexed(number));
        assert_eq!(behind.foreground(), CellColor::Default, "{number}");
    }
}

#[test]
fn a_color_by_its_red_green_and_blue_is_those_three_as_text_and_behind_it() {
    assert_eq!(styled("38;2;255;128;0").foreground(), rgb(255, 128, 0));
    assert_eq!(styled("48;2;1;2;3").background(), rgb(1, 2, 3));
    let both = styled("38;2;0;0;0;48;2;255;255;255");
    assert_eq!(both.foreground(), rgb(0, 0, 0));
    assert_eq!(both.background(), rgb(255, 255, 255));
}

// The library reads the form with colons too (`handle_colon_rgb`,
// `vte/src/ansi.rs`), with the color space's place left empty or
// left out.
#[test]
fn a_color_written_with_colons_is_the_same_color() {
    assert_eq!(styled("38:2:255:128:0").foreground(), rgb(255, 128, 0));
    assert_eq!(styled("38:2::255:128:0").foreground(), rgb(255, 128, 0));
    assert_eq!(styled("48:2:1:2:3").background(), rgb(1, 2, 3));
    assert_eq!(styled("38:5:200").foreground(), CellColor::Indexed(200));
    assert_eq!(styled("48:5:17").background(), CellColor::Indexed(17));
}

#[test]
fn each_mark_a_program_sets_is_the_cells() {
    assert_eq!(marks(styled("1")), [Mark::Bold]);
    assert_eq!(marks(styled("2")), [Mark::Dim]);
    assert_eq!(marks(styled("3")), [Mark::Italic]);
    assert_eq!(marks(styled("7")), [Mark::Inverse]);
    assert_eq!(marks(styled("8")), [Mark::Hidden]);
    assert_eq!(marks(styled("9")), [Mark::Struck]);
    assert_eq!(marks(styled("1;2")), [Mark::Bold, Mark::Dim]);
    assert_eq!(marks(styled("1;2;3;7;8;9")), Mark::ALL);
}

// A line under the text is asked for plainly (4) or by its kind
// after a colon.
#[test]
fn each_kind_of_line_under_the_text_a_program_asks_for_is_the_cells() {
    for (asked, kind) in [
        ("4", Underline::Single),
        ("4:1", Underline::Single),
        ("4:2", Underline::Double),
        ("4:3", Underline::Curly),
        ("4:4", Underline::Dotted),
        ("4:5", Underline::Dashed),
    ] {
        let cell = styled(asked);
        assert_eq!(cell.underline(), Some(kind), "{asked}");
        assert_eq!(marks(cell), [], "{asked}");
        assert_eq!(cell, Cell::new('x').with_underline(kind), "{asked}");
    }
    assert_eq!(styled("1").underline(), None);
}

// xterm, kitty and Ghostty read 21 as the double line. The library
// reads it as bold taken back, as the Linux console does
// (`[21] => Some(Attr::CancelBold)`, `vte/src/ansi.rs`), and Flux
// may not change the library: a program that wants the double line
// here asks for `4:2`.
#[test]
fn twenty_one_takes_back_bold_and_draws_no_double_line() {
    assert_eq!(styled("21").underline(), None);
    assert_eq!(marks(styled("1;3;21")), [Mark::Italic]);
    assert_eq!(styled("4;21").underline(), Some(Underline::Single));
}

// One line at most: a kind asked for after another takes its place.
#[test]
fn a_later_kind_of_line_takes_the_place_of_an_earlier() {
    assert_eq!(styled("4;4:3").underline(), Some(Underline::Curly));
    assert_eq!(styled("4:3;4").underline(), Some(Underline::Single));
    assert_eq!(styled("4:5;4:2").underline(), Some(Underline::Double));
    assert_eq!(styled("4:2;4:4").underline(), Some(Underline::Dotted));
}

// 24 and `4:0` take the line back whatever its kind, and nothing
// else; nothing else takes it back but the reset of everything.
#[test]
fn the_line_under_the_text_is_taken_back_by_its_own_resets_alone() {
    for kind in ["4", "4:2", "4:3", "4:4", "4:5"] {
        for reset in ["24", "4:0"] {
            let cell = styled(&format!("1;9;31;{kind};{reset}"));
            assert_eq!(cell.underline(), None, "{kind}, {reset}");
            assert_eq!(marks(cell), [Mark::Bold, Mark::Struck], "{kind}, {reset}");
            assert_eq!(cell.foreground(), RED, "{kind}, {reset}");
        }
        for other in ["22", "23", "27", "28", "29", "39", "49"] {
            assert!(
                styled(&format!("{kind};{other}")).underline().is_some(),
                "{kind}, {other}"
            );
        }
        assert_eq!(styled(&format!("{kind};0")), Cell::new('x'), "{kind}");
    }
}

// The line's own color (58) is read by the library and not drawn
// yet: it changes neither the line nor the text's color.
#[test]
fn a_color_asked_for_the_line_alone_leaves_the_cell_as_it_was() {
    let plain = Cell::new('x').with_underline(Underline::Curly);
    assert_eq!(styled("4:3;58:2::255:0:0"), plain);
    assert_eq!(styled("4:3;58;5;196"), plain);
    assert_eq!(styled("4:3;58;5;196;59"), plain);
}

// 22 takes back bold and dim together.
#[test]
fn each_reset_takes_back_its_own_and_leaves_the_rest() {
    let all = "1;2;3;7;8;9;31;44";
    for (reset, taken) in [
        ("22", vec![Mark::Bold, Mark::Dim]),
        ("23", vec![Mark::Italic]),
        ("27", vec![Mark::Inverse]),
        ("28", vec![Mark::Hidden]),
        ("29", vec![Mark::Struck]),
        ("39", vec![]),
        ("49", vec![]),
    ] {
        let left: Vec<Mark> = Mark::ALL
            .into_iter()
            .filter(|mark| !taken.contains(mark))
            .collect();
        let cell = styled(&format!("{all};{reset}"));
        assert_eq!(marks(cell), left, "{reset}");
        let foreground = if reset == "39" {
            CellColor::Default
        } else {
            RED
        };
        let background = if reset == "49" {
            CellColor::Default
        } else {
            BLUE
        };
        assert_eq!(cell.foreground(), foreground, "{reset}");
        assert_eq!(cell.background(), background, "{reset}");
    }
    assert_eq!(styled(&format!("{all};0")), Cell::new('x'));
    assert_eq!(styled(all).foreground(), RED);
}

#[test]
fn a_cell_keeps_the_style_it_was_written_in_when_the_program_changes_it_after() {
    let screen = fed(b"\x1b[1;31ma\x1b[0;3;42mb\x1b[mc");
    assert_eq!(
        screen.rows()[0].cells(),
        [
            Cell::new('a').with(Mark::Bold).with_foreground(RED),
            Cell::new('b')
                .with(Mark::Italic)
                .with_background(Ansi::Green.color()),
            Cell::new('c'),
        ]
    );
}

// The library's erase keeps the background a program has set and
// nothing else of its style (`Cell::reset`, `term/cell.rs`): the
// bar a status line draws to the screen's edge.
#[test]
fn an_erase_with_a_background_set_leaves_blank_cells_with_that_background_alone() {
    let screen = fed(b"\x1b[1;3;7;31;44mab\x1b[K");
    let row = screen.rows()[0].cells().to_vec();
    assert_eq!(row.len(), 20, "to the screen's edge");
    let written = Cell::new('a')
        .with(Mark::Bold)
        .with(Mark::Italic)
        .with(Mark::Inverse)
        .with_foreground(RED)
        .with_background(BLUE);
    assert_eq!(row[0], written);
    for erased in &row[2..] {
        assert_eq!(*erased, Cell::BLANK.with_background(BLUE));
    }
    assert_eq!(screen.rows()[1].cells(), [], "and no row but its own");
}

#[test]
fn a_whole_screen_erased_with_a_background_set_is_that_background_in_every_cell() {
    let screen = screen_cleared(b"\x1b[48;5;236m\x1b[2J");
    let behind = Cell::BLANK.with_background(CellColor::Indexed(236));
    for row in screen.rows() {
        assert_eq!(row.cells(), [behind; 20]);
    }
}

fn screen_cleared(bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(20, 3);
    assert_eq!(happened(&mut screen, bytes).len(), 1, "the clear");
    screen
}

// An erase with only its colors swapped leaves plain blanks: the
// swap is a mark, and the library's erase keeps no mark.
#[test]
fn an_erase_with_the_colors_swapped_and_no_background_leaves_the_row_empty() {
    let screen = fed(b"\x1b[7m\x1b[K");
    assert_eq!(screen.rows()[0].cells(), []);
}

#[test]
fn blanks_a_program_writes_with_its_colors_swapped_are_kept() {
    let screen = fed(b"\x1b[7m   \x1b[m");
    assert_eq!(
        screen.rows()[0].cells(),
        [Cell::BLANK.with(Mark::Inverse); 3]
    );
}

// Its second cell is the blank the library keeps there, in the
// colors the character was written in, so a bar under it is whole.
#[test]
fn both_cells_of_a_wide_character_have_its_background() {
    let screen = fed("\x1b[44m\u{6f22}".as_bytes());
    assert_eq!(
        screen.rows()[0].cells(),
        [
            Cell::new('\u{6f22}')
                .with_background(BLUE)
                .of_kind(CellKind::Wide),
            Cell::BLANK
                .with_background(BLUE)
                .of_kind(CellKind::WideSpacer),
        ]
    );
}

#[test]
fn a_tab_over_a_colored_bar_keeps_the_bars_cells() {
    let screen = fed(b"\x1b[44m\x1b[K\x1b[ma\tb");
    let row = screen.rows()[0].cells().to_vec();
    assert_eq!(row[0], Cell::new('a'));
    assert_eq!(row[1], Cell::BLANK.with_background(BLUE));
    assert_eq!(row[8], Cell::new('b'));
}
