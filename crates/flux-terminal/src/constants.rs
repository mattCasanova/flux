// The OSCs that name a color, by their first part: one of the 256
// by its number, and the three a terminal has besides, which xterm
// numbers one after another.
pub(crate) const NUMBERED: &str = "4";
pub(crate) const FOREGROUND: &str = "10";
pub(crate) const BACKGROUND: &str = "11";
pub(crate) const CURSOR: &str = "12";

// The OSC that asks something of the clipboard, by its first part, and the
// letters of its second that name the one clipboard Flux has.
pub(crate) const CLIPBOARD: &str = "52";
pub(crate) const CLIPBOARDS: &[u8] = b"cps";
// The most text one ask may put on the clipboard, in bytes, counted once it
// is out of its base64: the old Flux's.
pub(crate) const COPY_MOST: usize = 1024 * 1024;

// In the place of a color or of text to copy, what asks what is there.
pub(crate) const QUESTION: &[u8] = b"?";

// What begins an answer, and the two ways one ends: as a question
// ended by a bell, and as one ended by ST.
pub(crate) const OSC: &str = "\x1b]";
pub(crate) const BELL: &str = "\x07";
pub(crate) const ST: &str = "\x1b\\";

// The OSC of the Program Status Protocol, by its first part; what asks
// whether the terminal listens; and what Flux answers, the old Flux's
// word for word: the states it understands, and the kinds of "blocked",
// which nothing here reads yet.
pub(crate) const STATUS: &str = "7501";
pub(crate) const STATUS_QUESTION: &str = "?";
pub(crate) const STATUS_ANSWER: &str =
    "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";
pub(crate) const STATUS_CLEAR: &str = "clear";
// The old Flux's bounds: the longest a whole report may be, the most
// records kept, and the longest a key, an id, a part of an id and how
// many parts.
pub(crate) const STATUS_MOST_BYTES: usize = 4096;
pub(crate) const STATUS_MOST_RECORDS: usize = 256;
pub(crate) const STATUS_KEY_MOST: usize = 16;
pub(crate) const STATUS_ID_MOST: usize = 128;
pub(crate) const STATUS_ID_PART_MOST: usize = 32;
pub(crate) const STATUS_ID_DEPTH_MOST: usize = 8;

// How many lines a terminal keeps of what has left its screen's top
// where nobody says: what the settings have where their file says
// nothing, which a test of the engine holds this to.
pub(crate) const SCROLLBACK_LINES: usize = 10_000;

// Where a read that may move more than a thousand rows off a screen
// is cut (`pieces.rs`): after this many line feeds, and at this many
// rows' worth of bytes. So a piece moves a thousand rows at most as
// they are counted there, which is how many the library spares.
pub(crate) const ROWS_A_PIECE: usize = 500;

// A read no longer than this is fed whole, and not looked at to see
// how many rows it may move: what a Mac's PTY gives at most. A byte
// moves one row at most, so it moves more than the library spares
// only where nearly every byte is a line feed.
pub(crate) const BYTES_FED_WHOLE: usize = 1024;
