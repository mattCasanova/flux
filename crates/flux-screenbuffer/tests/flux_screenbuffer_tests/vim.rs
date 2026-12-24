use flux_cells::{Ansi, Cell, Cursor};
use flux_screenbuffer::{Cleared, Happened, Modes, Screen, Title};

use crate::helpers::{happened, replied, screen, text, told};

// A real vim, recorded on 2026-12-23 with the system's `script`
// (macOS, Vim 9.1) at 80 columns by 24 rows, `TERM=xterm-256color`,
// a made-up home and nothing else in its environment:
//
//     stty rows 24 cols 80
//     printf 'before vim\r\n'
//     vim -u NONE -i NONE -N notes.txt
//     printf 'after vim\r\n'
//
// with `j`, `j`, `l`, `G` and `:q` typed into it, a part of a second
// apart. `notes.txt` is the four lines below. Nothing answered vim's
// questions, so it waited each out. The bytes hold no path, no user
// name and no host name.
const TAPE: &[u8] = include_bytes!("../tapes/vim-80x24.bin");

const NOTES: [&str; 4] = [
    "one small file",
    "with four lines",
    "for a recorded vim",
    "to show and leave",
];

fn found(needle: &[u8]) -> Vec<usize> {
    TAPE.windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(at, _)| at)
        .collect()
}

// Where vim is at rest with the file on screen: it hides the cursor
// for the last time just before it draws the `:q` that ends it.
fn at_rest() -> usize {
    *found(b"\x1b[?25l").last().expect("vim hides the cursor")
}

#[test]
fn the_tape_is_the_one_recorded() {
    assert_eq!(TAPE.len(), 2277);
    assert!(TAPE.starts_with(b"before vim\r\r\n\x1b[?1049h"));
    assert!(TAPE.ends_with(b"\x1b[?1049l\x1b[?25h\x1b[>4;mafter vim\r\r\n"));
}

#[test]
fn while_vim_shows_the_screen_holds_the_file_its_tildes_and_its_status_line() {
    let mut screen = screen(80, 24);
    let _told = happened(&mut screen, &TAPE[..at_rest()]);
    assert_eq!(screen.in_front(), Screen::Alternate);
    let rows = text(&screen);
    assert_eq!(rows.len(), 24);
    assert_eq!(rows[..4], NOTES);
    for (row, held) in rows.iter().enumerate().take(23).skip(4) {
        assert_eq!(held, "~", "row {row}");
    }
    assert_eq!(rows[23], "\"notes.txt\" 4L, 68B");
}

// `j`, `j`, `l` and then `G`, which goes to the last line's first
// column. Vim asks for no shape of its own here.
#[test]
fn while_vim_shows_its_cursor_is_shown_at_the_start_of_the_file_s_last_line() {
    let mut screen = screen(80, 24);
    let _while_shown = happened(&mut screen, &TAPE[..at_rest()]);
    assert_eq!(screen.cursor(), Cursor::at(0, 3));
    let _as_it_leaves = happened(&mut screen, &TAPE[at_rest()..]);
    assert_eq!(
        screen.cursor(),
        Cursor::at(0, 2),
        "back on the main screen, under the two lines printed there"
    );
}

// With no settings of its own vim colors one thing: the tildes on
// the rows past the file's end, in bright blue (`CSI 94 m`).
#[test]
fn while_vim_shows_the_files_text_is_in_the_default_color_and_its_tildes_in_bright_blue() {
    let mut screen = screen(80, 24);
    let _told = happened(&mut screen, &TAPE[..at_rest()]);
    let rows = screen.rows();
    for (row, held) in rows.iter().enumerate().take(4) {
        assert!(
            held.cells()
                .iter()
                .all(|cell| *cell == Cell::new(cell.character())),
            "row {row}: the file's own text is plain"
        );
    }
    let tilde = Cell::new('~').with_foreground(Ansi::BrightBlue.color());
    for (row, held) in rows.iter().enumerate().take(23).skip(4) {
        assert_eq!(held.cells(), [tilde], "row {row}");
    }
    assert_eq!(
        rows[23].cells()[0],
        Cell::new('"'),
        "the status line is plain"
    );
}

// vim asks for the arrows in their application form for as long as
// it shows, and with them for marks round a paste and to be told of
// the keyboard gained and lost, and takes all three back as it
// leaves.
#[test]
fn vim_asks_for_the_cursor_keys_while_it_shows_and_not_once_it_has_quit() {
    let mut screen = screen(80, 24);
    let _shown = happened(&mut screen, &TAPE[..at_rest()]);
    assert_eq!(
        screen.modes(),
        Modes {
            app_cursor: true,
            in_front: Screen::Alternate,
            bracketed_paste: true,
            focus_reports: true,
            ..Modes::default()
        }
    );
    let _quit = happened(&mut screen, &TAPE[at_rest()..]);
    assert_eq!(screen.modes(), Modes::default());
}

// It keeps a title and an icon's name, which are one to the library, and
// puts both back: there was none.
#[test]
fn the_tape_tells_a_switch_in_and_a_switch_out_with_vims_clear_and_its_questions_between() {
    let mut screen = screen(80, 24);
    assert_eq!(
        happened(&mut screen, TAPE),
        [
            Happened::Switched(Screen::Alternate),
            Happened::Cleared(Cleared::Screen),
            replied(b"\x1b[2;2R"),
            replied(b"\x1b[3;1R"),
            replied(b"\x1b[>0;2600;1c"),
            Happened::Titled(Title::PutBack(None)),
            Happened::Titled(Title::PutBack(None)),
            Happened::Switched(Screen::Main),
        ]
    );
}

#[test]
fn after_vim_quits_the_main_screen_is_as_it_was_before_it_started() {
    let enters = found(b"\x1b[?1049h");
    assert_eq!(enters.len(), 1);
    let (before, vim) = TAPE.split_at(enters[0]);
    let mut screen = screen(80, 24);
    assert_eq!(happened(&mut screen, before), []);
    let as_it_was = text(&screen);
    assert_eq!(as_it_was[0], "before vim");
    assert!(as_it_was[1..].iter().all(String::is_empty));
    let all = told(&mut screen, vim);
    let back = all
        .iter()
        .find(|told| told.happened == Happened::Switched(Screen::Main))
        .expect("vim leaves the alternate screen");
    assert_eq!(back.rows, as_it_was, "at the byte that brought it back");
    assert_eq!(screen.in_front(), Screen::Main);
    let after = text(&screen);
    assert_eq!(after[..2], ["before vim", "after vim"]);
    assert!(after[2..].iter().all(String::is_empty));
}

#[test]
fn the_tape_fed_a_byte_at_a_time_tells_the_same_and_leaves_the_same_screen() {
    let mut whole = screen(80, 24);
    let told_whole = told(&mut whole, TAPE);
    let mut by_bytes = screen(80, 24);
    let mut told_by_bytes = Vec::new();
    for byte in TAPE.chunks(1) {
        told_by_bytes.extend(told(&mut by_bytes, byte));
    }
    assert_eq!(told_by_bytes, told_whole);
    assert_eq!(text(&by_bytes), text(&whole));
}
