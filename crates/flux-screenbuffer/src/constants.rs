// The least the library can hold: it needs two columns for a wide
// character, and says of fewer that they "can cause all kind of
// bugs" (its `MIN_COLUMNS` and `MIN_SCREEN_LINES`, `term/mod.rs`).
pub(crate) const LEAST_COLUMNS: u16 = 2;
pub(crate) const LEAST_ROWS: u16 = 1;

// No row that leaves the top of the screen is kept: nothing reads
// the library's history until rows are lifted off the screen, and
// rows it kept would come back onto a screen made taller.
pub(crate) const HISTORY_ROWS: usize = 0;

// The longest OSC handed on whole, in bytes. The largest thing Flux
// reads from one is text for the clipboard, which the old Flux took
// up to a mebibyte of, a third longer as it is sent.
pub(crate) const OSC_MOST: usize = 2 * 1024 * 1024;

// The parser keeps this many parts of an OSC (`MAX_OSC_PARAMS`,
// `vte/src/lib.rs`). What follows is in no part: it is dropped, its
// `;` with it, and no word said, so one that comes with this many
// may have lost its end.
pub(crate) const OSC_PARTS_KEPT: usize = 16;
pub(crate) const OSC_BETWEEN_PARTS: u8 = b';';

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
