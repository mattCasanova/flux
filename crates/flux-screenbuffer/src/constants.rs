use flux_cells::Mark;
use flux_core_screenbuffer::Marks;
use flux_math::PixelSize;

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

// What the parts of an OSC are joined by in the payload told. It is
// public, so whoever takes a payload apart splits it by what it was
// joined by here, and the two cannot come to disagree.
pub const OSC_BETWEEN_PARTS: u8 = b';';

// The core's bit for each mark a cell can have.
pub(crate) const MARKS: [(Marks, Mark); 6] = [
    (Marks::BOLD, Mark::Bold),
    (Marks::ITALIC, Mark::Italic),
    (Marks::DIM, Mark::Dim),
    (Marks::INVERSE, Mark::Inverse),
    (Marks::HIDDEN, Mark::Hidden),
    (Marks::STRUCK, Mark::Struck),
];

// How many colors a program can ask for by name: the eight and
// their bright ones, numbered as the palette's first sixteen are.
pub(crate) const NAMED_COLORS: u8 = 16;

// The core keeps a tab in the cell it began in, for copying. It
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

// What the name and version are answered between, as xterm answers.
pub(crate) const NAME_ANSWER_BEGINS: &str = "\x1bP>|";
pub(crate) const NAME_ANSWER_ENDS: &str = "\x1b\\";

// What a PTY is told of a screen whose size in pixels is not known.
pub(crate) const PIXELS_NOT_KNOWN: PixelSize = PixelSize {
    width: 0,
    height: 0,
};

// What the screen's size in pixels is answered between (`CSI 14 t`),
// as xterm answers: its height, a `;`, and its width.
pub(crate) const PIXELS_ANSWER_BEGINS: &str = "\x1b[4;";
pub(crate) const PIXELS_ANSWER_ENDS: &str = "t";
