use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use flux_cells::{CellKind, Mark, Underline};

// The least the library can hold (its `MIN_SCREEN_LINES`, `term/mod.rs`).
pub(crate) const LEAST_ROWS: u16 = 1;

// The most rows kept once they have left the top of the main
// screen, which is the library's bound on its history. Nothing
// scrolls to them. They wait there to be lifted, and whoever feeds
// the screen is told before they could be more than this. Where
// nobody lifts, they are kept for a screen made taller or wider to
// show again, as a plain terminal does, and past this many the
// oldest goes. A taller screen takes back as many rows as it
// gained. A wider one takes back what the narrower one wrapped off
// its top: a screen of 100 rows by 400 columns, every row full, is
// 2,000 rows in a pane cut to 20 columns. The library makes them as
// rows leave, a thousand at a time (`MAX_CACHE_SIZE`,
// `grid/storage.rs`), so a bound under a thousand saves nothing. A
// row is 32 bytes and 24 more for each column: with all of them
// kept, 3.9 MB for a pane of 80 columns and 24 MB for one of 500.
// The old Flux kept 10,000 here, its `[scrollback] lines`: that
// setting is for rows a person can scroll to, and is not read yet.
pub(crate) const HISTORY_ROWS: usize = 2_000;

// The most rows of one line left waiting above the screen while the
// line goes on onto it. A line is lifted whole, once its last row
// has left the screen, so that until then the library wraps it
// again with the screen at a new width. A line of this many rows
// and more is lifted before it is whole, this many rows at a time,
// or the library's bound would drop its start with no word. Half
// the bound: after a lift under half of it is taken up, so more
// than a thousand rows, which is more than a screen has, can leave
// the screen before rows wait again.
pub(crate) const LINE_ROWS_HELD: usize = HISTORY_ROWS / 2;

// The most rows left waiting above a screen from one feed to the
// next, by whoever would sooner let the oldest go than make lines of
// them (`ScreenBuffer::with_rows_waiting`): a flood of short lines is
// then mostly rows that nobody ever reads. They are a scrollback's
// lines not yet made, so this is how long a scrollback can be and
// still be left unmade: the 10,000 lines Flux keeps unless told
// otherwise, at a row and four fifths a line. The library makes rows
// as they leave the screen and none before, so this is a ceiling,
// and costs nothing where few wait.
pub(crate) const ROWS_HELD: usize = 18_000;

// And the most cells in those rows, which holds a wide screen to
// fewer of them. A row is 32 bytes and 24 more for each column,
// written on or not: 18,000 rows are 58 MB at 133 columns, and would
// be 218 MB at 500. So many cells are 58 MB at any width.
pub(crate) const CELLS_HELD: usize = ROWS_HELD * 133;

// The library's bound while it is out of the way, for the one call
// that may move more rows off the screen's top than there is room
// for: the rows past `HISTORY_ROWS` are then there to be lifted,
// and are not gone. More rows than a machine has room for, and a
// number the library's own arithmetic holds: it makes an `i32` of
// how many rows are kept (`topmost_line`, `grid/mod.rs`) and adds a
// screen's rows to the bound (`shrink_columns`, `grid/resize.rs`).
pub(crate) const NO_BOUND: usize = 1 << 30;

// The longest OSC handed on whole, in bytes. The largest thing Flux
// reads from one is text for the clipboard, which the old Flux took
// up to a mebibyte of, a third longer as it is sent.
pub(crate) const OSC_MOST: usize = 2 * 1024 * 1024;

// The most of a program's title handed on, in bytes: as much as a row makes
// a line of (500 characters, `flux-views`), were each as long as one can
// be. More is cut, between two characters.
pub(crate) const TITLE_MOST: usize = 2_048;

// The parser keeps this many parts of an OSC (`MAX_OSC_PARAMS`,
// `vte/src/lib.rs`). What follows is in no part: it is dropped, its
// `;` with it, and no word said, so one that comes with this many
// may have lost its end.
pub(crate) const OSC_PARTS_KEPT: usize = 16;

// What the parts of an OSC are joined by in the payload told. It is
// public, so whoever takes a payload apart splits it by what it was
// joined by here, and the two cannot come to disagree.
pub const OSC_BETWEEN_PARTS: u8 = b';';

// The last byte of each control sequence read here, and what marks
// one as private.
pub(crate) const ERASE_IN_DISPLAY: char = 'J';
pub(crate) const CURSOR_UP: char = 'A';
pub(crate) const LOOK: char = 'm';
pub(crate) const SCROLL_UP: char = 'S';
pub(crate) const DELETE_LINES: char = 'M';
pub(crate) const REPEAT: char = 'b';
pub(crate) const SET_MODE: char = 'h';
pub(crate) const RESET_MODE: char = 'l';
pub(crate) const PRIVATE: u8 = b'?';
pub(crate) const FULL_RESET: u8 = b'c';
// The end of an OSC, which moves no cursor.
pub(crate) const ST_LAST_BYTE: u8 = b'\\';
pub(crate) const LINE_FEED: u8 = b'\n';
pub(crate) const CARRIAGE_RETURN: u8 = b'\r';
pub(crate) const BELL: u8 = 0x07;
pub(crate) const IDENTIFY: u8 = b'Z';

// What an erase in display erases, by its first number.
pub(crate) const ERASE_BELOW: u16 = 0;
// The looks zsh turns off, a sequence each, straight before it erases
// and draws its prompt: all of them, then inverse, then underline.
pub(crate) const ZSH_DRAWS_AFTER: [u16; 3] = [0, 27, 24];
pub(crate) const ERASE_SCREEN: u16 = 2;
pub(crate) const ERASE_SCROLLBACK: u16 = 3;

// Private modes. Any of the first three may switch screens in some
// terminal; whether this one did is the library's to say.
pub(crate) const ALTERNATE_SCREEN_MODES: [u16; 3] = [47, 1047, 1049];
pub(crate) const BATCH_MODE: u16 = 2026;
// Set or reset, the library clears the screen for it and changes no
// width.
pub(crate) const COLUMNS_MODE: u16 = 3;

// The control sequences the library may answer end in one of these:
// what the terminal is (`c`), a status or the cursor's place (`n`),
// a mode's state (`p`), the screen's size (`t`), the keyboard's
// mode (`u`).
pub(crate) const ANSWERED: [char; 5] = ['c', 'n', 'p', 't', 'u'];

// The library's flag for each mark a cell can have. `Flags::DIM`
// alone: its `DIM_BOLD` is both bits, and would find dim text only
// where it is bold too.
pub(crate) const MARKS: [(Flags, Mark); 6] = [
    (Flags::BOLD, Mark::Bold),
    (Flags::ITALIC, Mark::Italic),
    (Flags::DIM, Mark::Dim),
    (Flags::INVERSE, Mark::Inverse),
    (Flags::HIDDEN, Mark::Hidden),
    (Flags::STRIKEOUT, Mark::Struck),
];

// The library's flag for each kind of line under a cell's text. It
// keeps one of them at most: a program that asks for a kind takes
// back whichever it had.
pub(crate) const UNDERLINES: [(Flags, Underline); 5] = [
    (Flags::UNDERLINE, Underline::Single),
    (Flags::DOUBLE_UNDERLINE, Underline::Double),
    (Flags::UNDERCURL, Underline::Curly),
    (Flags::DOTTED_UNDERLINE, Underline::Dotted),
    (Flags::DASHED_UNDERLINE, Underline::Dashed),
];

// Every flag of the two tables above. A cell with none of them, as
// most cells of a screen are, is asked so once and not once a flag.
pub(crate) const MARKED: Flags = Flags::BOLD
    .union(Flags::ITALIC)
    .union(Flags::DIM)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT)
    .union(Flags::ALL_UNDERLINES);

// The library's flag for each thing a cell can be of a wide
// character, searched from the first row. A cell with none of them
// is an ordinary one.
pub(crate) const KINDS: [(Flags, CellKind); 3] = [
    (Flags::WIDE_CHAR, CellKind::Wide),
    (Flags::WIDE_CHAR_SPACER, CellKind::WideSpacer),
    (Flags::LEADING_WIDE_CHAR_SPACER, CellKind::EdgeSpacer),
];

// The library's cursor until a program asks for a shape. A program
// can ask for a block, an underline or a beam and for nothing else
// (`CSI n SP q` and OSC 50, `vte/src/ansi.rs`), so this shape found
// says that none was asked for, or that the asking was taken back
// (`CSI 0 SP q`, a full reset).
pub(crate) const SHAPE_NOT_ASKED: CursorStyle = CursorStyle {
    shape: CursorShape::HollowBlock,
    blinking: false,
};

// The library keeps a tab in the cell it began in, for copying. It
// draws as nothing.
pub(crate) const TAB: char = '\t';

// What a program started on this screen is told the terminal is,
// as the values of `TERM` and `COLORTERM`: the old Flux's. They are
// here, beside what answers a program that asks the terminal itself
// what it is, as both must be true of the one screen: whoever
// starts a shell hands these two on and writes neither again.
pub const TERM: &str = "xterm-256color";
pub const COLORTERM: &str = "truecolor";

// What the terminal is called and its version, as a shell is told
// them (`TERM_PROGRAM`, `TERM_PROGRAM_VERSION`) and as a program is
// answered that asks the terminal itself (`CSI > q`, XTVERSION). One
// version is written for all of Flux's crates, so this crate's is
// Flux's.
pub const TERM_PROGRAM: &str = "Flux";
pub const TERM_PROGRAM_VERSION: &str = env!("CARGO_PKG_VERSION");

// The question of the terminal's name and version, which the library
// does not answer: its last byte, the mark before it, and the one
// number it may come with. Without the mark, or with a space for
// one, the same last byte sets the cursor's shape.
pub(crate) const ASKS_THE_NAME: char = 'q';
pub(crate) const OF_THE_TERMINAL: u8 = b'>';
pub(crate) const THE_NAME: u16 = 0;
// What the name and version are answered between, as xterm answers.
pub(crate) const NAME_ANSWER_BEGINS: &str = "\x1bP>|";
pub(crate) const NAME_ANSWER_ENDS: &str = "\x1b\\";

// How many cells at a row's end are looked at together for whether
// anything was written there.
pub(crate) const CELLS_AT_A_TIME: usize = 8;
