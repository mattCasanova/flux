use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use flux_cells::Mark;

// The least the library can hold: it needs two columns for a wide
// character, and says of fewer that they "can cause all kind of
// bugs" (its `MIN_COLUMNS` and `MIN_SCREEN_LINES`, `term/mod.rs`).
pub(crate) const LEAST_COLUMNS: u16 = 2;
pub(crate) const LEAST_ROWS: u16 = 1;

// The most rows kept once they have left the top of the main
// screen. Nothing scrolls to them: they are kept for a screen made
// taller or wider to show again, as a plain terminal does. A taller
// screen takes back as many rows as it gained. A wider one takes
// back what the narrower one wrapped off its top: a screen of 100
// rows by 400 columns, every row full, is 2,000 rows in a pane cut
// to 20 columns. The library makes them as rows leave, a thousand
// at a time (`MAX_CACHE_SIZE`, `grid/storage.rs`), so a bound under
// a thousand saves nothing. A row is 32 bytes and 24 more for each
// column: with all of them kept, 3.9 MB for a pane of 80 columns
// and 24 MB for one of 500. The old Flux kept 10,000 here, its
// `[scrollback] lines`: that setting is for rows a person can
// scroll to, and is not read yet.
pub(crate) const HISTORY_ROWS: usize = 2_000;

// The longest OSC handed on whole, in bytes. The largest thing Flux
// reads from one is text for the clipboard, which the old Flux took
// up to a mebibyte of, a third longer as it is sent.
pub(crate) const OSC_MOST: usize = 2 * 1024 * 1024;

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
pub(crate) const SET_MODE: char = 'h';
pub(crate) const RESET_MODE: char = 'l';
pub(crate) const PRIVATE: u8 = b'?';
pub(crate) const FULL_RESET: u8 = b'c';
pub(crate) const IDENTIFY: u8 = b'Z';

// What an erase in display erases, by its first number.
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
pub(crate) const MARKS: [(Flags, Mark); 5] = [
    (Flags::BOLD, Mark::Bold),
    (Flags::ITALIC, Mark::Italic),
    (Flags::DIM, Mark::Dim),
    (Flags::INVERSE, Mark::Inverse),
    (Flags::HIDDEN, Mark::Hidden),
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
