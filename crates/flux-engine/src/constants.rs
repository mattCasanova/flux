use std::ops::RangeInclusive;
use std::time::Duration;

use flux_cells::Mark;
use flux_drawlist::Icon;
use flux_log::LogConfig;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
// Its folders' name, the old Flux's, so both read one settings file.
pub(crate) const FOLDER: &str = "flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    file_name: FOLDER,
    version: VERSION,
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
    warnings_only: &LOG_WARNINGS_ONLY,
};
// The terminal's library and its parser log what a program printed,
// at debug and at trace: a title, a link's address, each OSC they
// have no use for, a shell's marks among them. No line of the log
// may hold that, so theirs are written only as warnings and errors. So
// are those of the library that shapes text, which logs each run it
// shapes, at trace. A test of `flux-screenbuffer` (`log.rs`) and one of
// `flux-renderer` (`glyphs.rs`) hold every such line to these names.
const LOG_WARNINGS_ONLY: [&str; 3] = ["alacritty_terminal", "vte", "cosmic_text"];

// Where the environment names the person's shell, and the folders a
// shell named with no folder is looked for in.
pub(crate) const SHELL_VARIABLE: &str = "SHELL";
pub(crate) const SEARCH_PATH_VARIABLE: &str = "PATH";
// A Mac's launcher, the parent of what the Dock, Finder or `open`
// starts. A program a shell starts has that shell for its parent.
pub(crate) const LAUNCHER: u32 = 1;
// Set by a Linux desktop's launcher to the process it started. A
// program started from that one inherits it, with a number that is
// not its own.
pub(crate) const DESKTOP_LAUNCHED_VARIABLE: &str = "GIO_LAUNCHED_DESKTOP_FILE_PID";
// Where a person has zsh read their startup files, if not in their
// home.
pub(crate) const ZDOTDIR_VARIABLE: &str = "ZDOTDIR";
// Under Flux's state folder: the files its shells read as they
// start.
pub(crate) const SCRIPTS_FOLDER: &str = "shell";
// Under the state folder: the tabs Flux closed with. A build made to
// work on Flux keeps its own (Matt, 2026-12-31), so a `cargo run` quit
// with one tab does not write over the tabs the Flux in daily use is to
// come back to, and the two run side by side, each with its own.
pub(crate) const SESSION_FOLDER: &str = if cfg!(debug_assertions) {
    "session-debug"
} else {
    "session"
};
// The old Flux's: the longest a change to the tabs waits to be on disk.
pub(crate) const TABS_SAVE_DELAY: Duration = Duration::from_secs(1);
// How far a key moves the size of the terminal's text, in points: the
// old Flux's, and the settings page's own step.
pub(crate) const TEXT_SIZE_STEP: f32 = 1.0;
pub(crate) const BRANCHES_THREAD: &str = "flux-branches";
pub(crate) const CHANGES_THREAD: &str = "flux-changes";
// What a press on the strip's folder and on its branch types at the prompt.
pub(crate) const PICK_FOLDER_LINE: &str = "cd ";
pub(crate) const PICK_BRANCH_LINE: &str = "git checkout ";

// How often the settings file is looked at for a change, the old Flux's;
// and what a theme's file is named after its name.
pub(crate) const SETTINGS_LOOKED_AT_EVERY: Duration = Duration::from_secs(1);
pub(crate) const THEME_FILE_ENDS: &str = "toml";
pub(crate) const THEME_WRITER_THREAD: &str = "flux-theme-writer";
// What a notice says of a color set on the settings page: before why it
// was not set; where nothing writes themes; before the title of a copy
// made for it (the old Flux's words); and where the settings file could
// not be told the copy's name (the old Flux's too).
pub(crate) const COLOR_NOT_CHANGED: &str = "color not changed: ";
pub(crate) const NO_THEME_WRITER: &str = "nothing is writing themes";
pub(crate) const NOW_ON_A_COPY: &str = "now editing a copy: ";
pub(crate) const COPY_NOT_NAMED: &str = "color not changed: the settings file could not be written";
// The old Flux's: after a program's write to the clipboard is carried out,
// its pane's next ones wait this long, and of a refusal for one reason in
// a pane the log says the first and each one of this many.
pub(crate) const COPY_WINDOW: Duration = Duration::from_millis(100);
pub(crate) const REFUSAL_SAID_EVERY: u64 = 1000;
// The old Flux's: a blinking cursor is on for this long and off for as
// long.
pub(crate) const CURSOR_TURN: Duration = Duration::from_millis(530);
// How often a bar that slides along a tab's row is drawn again: thirty
// times a second. Each frame is the whole window drawn and shown anew,
// about two thousandths of a second of the processor on the mini, so the
// pace is the cost: 13% of a core at sixty a second, 7% at thirty, 4% at
// fifteen. And asked for as often as a 60 Hz screen shows them, the
// frames wait in line for the screen, and the thread that draws them
// waits with them and takes no key meanwhile: four fifths of its time,
// read on the mini.
pub(crate) const BAR_FRAME: Duration = Duration::from_millis(33);
// The old Flux's: a program that reads keys waits for the person once it has
// written nothing this long. Longer than the usual programs that draw again
// by themselves take to (`top` 1s, `htop` 1.5s, `watch` 2s), so those read
// as at work. And how often a command that runs is looked at for it.
pub(crate) const QUIET_AFTER: Duration = Duration::from_secs(3);
pub(crate) const LOOKS_EVERY: Duration = Duration::from_secs(1);
pub(crate) const RANDOM_SOURCE: &str = "/dev/urandom";
// The one place the engine says which platform's keyboard a key
// typed to a shell is read as. What the keyboard is, the platform
// and the settings together, is a value made from this at start
// and handed on (`keyboard.rs`).
pub(crate) const ON_A_MAC: bool = cfg!(target_os = "macos");

// The old Flux's: how close together a key and a menu pick of one
// action count as one press sent twice. Far shorter than a held
// key's repeat.
pub const SAME_PRESS: Duration = Duration::from_millis(30);

// What a paste says on screen where it does not paste. The first
// is the old Flux's, for a clipboard that holds a picture and no
// text: Flux pastes no picture, and a program that takes them
// (Claude Code) reads the clipboard itself when Ctrl+V reaches it.
// The second is the old Flux's too, for a file whose name is not
// text or holds a control character. The others are for a paste
// its program is not reading, for one that would make a command longer
// than any shell's mark says of one, and for files pasted to what takes
// none, which today is the sidebar's search field.
pub(crate) const PICTURE_ONLY: &str =
    "the clipboard holds a picture: Ctrl+V pastes it into a program that takes pictures";
pub(crate) const NAME_NOT_TYPED: &str = "that file's name cannot be typed";
pub(crate) const PASTE_NOT_SENT: &str = "the program is not reading: the paste was not sent";
pub(crate) const PASTE_TOO_LONG: &str = "too long to paste: a command holds 64 KB at most";
pub(crate) const FILES_NOT_TAKEN: &str = "files cannot be pasted here";
pub(crate) const SETTINGS_NOT_SPLIT: &str = "the settings page is not split";
// The old Flux's, of the tabs kept for the next start.
pub(crate) const TABS_HELD_BY_ANOTHER: &str =
    "another Flux is running: this window's tabs will not be kept";
pub(crate) const TABS_NO_FOLDER: &str = "tabs will not be kept: the session folder cannot be used";
pub(crate) const TABS_NOT_RESTORED: &str =
    "the tabs Flux closed with could not be opened again: see the log";
pub(crate) const TABS_NOT_SAVED: &str = "could not save the tabs: see the log";

// The old Flux's: a notch of a wheel that counts in lines is one
// row. (A wheel that says how far it moved, a trackpad, goes that
// far.)
pub(crate) const ROWS_A_NOTCH: f32 = 1.0;
// As many notches of the wheel a key that scrolls a page turns the settings
// page, which says no height of its own.
pub(crate) const PAGE_KEY_NOTCHES: f32 = 10.0;
// The most arrows one turn of the wheel is sent as, to a program
// on the alternate screen: no wheel turns as far at once, and a
// number past it is not sent a program as megabytes of keys.
pub(crate) const MOST_WHEEL_ARROWS: usize = 1_000;

// The test card's ruler: a figure at every tenth column, saying
// which ten, and between two of them dashes with a cross at the
// fifth. And what the card writes where its pane has no folder.
pub(crate) const CARD_TENTH: u16 = 10;
pub(crate) const CARD_BETWEEN_TENS: &str = "----+----";
pub(crate) const CARD_NO_FOLDER: &str = "no folder";
// A figure for each of the sixteen colors, which the card writes
// in that color, and the name of each mark, written with it.
pub(crate) const CARD_SIXTEEN: &str = "0123456789abcdef";
pub(crate) const CARD_MARKS: [(&str, Mark); 4] = [
    ("bold", Mark::Bold),
    ("italic", Mark::Italic),
    ("dim", Mark::Dim),
    ("inverse", Mark::Inverse),
];
// Of the 256 past the sixteen, what the card shows behind blank
// cells: the cube's six levels of red, then of green, then of
// blue, each from black, and after them every gray.
pub(crate) const CARD_CUBE: [u8; 18] = [
    16, 52, 88, 124, 160, 196, 16, 22, 28, 34, 40, 46, 16, 17, 18, 19, 20, 21,
];
pub(crate) const CARD_GRAYS: RangeInclusive<u8> = 232..=255;

// How long a pane's box has been without the keys before it looks it: a
// command that is done sooner changes no color.
pub(crate) const BOX_DIMS_AFTER: Duration = Duration::from_millis(150);
// How long a prompt has been open before its shell is asked what lies on its
// line. A command typed ahead has long begun by then.
pub(crate) const ASK_AFTER: Duration = Duration::from_millis(50);

// The old Flux's: how soon after one press another is one of a run, and how
// far from it, in points; and, of a selection dragged past a pane's edge, how
// often it scrolls and the most rows it goes each time.
pub(crate) const A_RUN_OF_PRESSES: Duration = Duration::from_millis(500);
pub(crate) const SPREAD_OF_A_RUN: f32 = 5.0;
pub(crate) const SCROLL_WHILE_DRAGGED: Duration = Duration::from_millis(30);
pub(crate) const FASTEST_DRAG_SCROLL: f32 = 5.0;

// The old Flux's: a longer line is read by nobody as a command, and has no
// colors; and how many of one line's words the disk is asked for.
pub(crate) const MOST_COLORED_BYTES: usize = 20_000;
pub(crate) const MOST_PATHS_LOOKED_AT: usize = 48;
// What the disk said is kept for a line, up to so many paths.
pub(crate) const MOST_PATHS_KNOWN: usize = 1_000;

// What the list of the commands run before says: the old Flux's words, but that
// Enter puts a command in the box.
pub(crate) const HISTORY_TITLE: &str = "HISTORY";
pub(crate) const TYPE_TO_SEARCH: &str = "type to search";
pub(crate) const NOTHING_MATCHES: &str = "nothing matches";
// The list of things to do, over the whole window: its title, and the mark
// before each.
pub(crate) const PALETTE_TITLE: &str = "COMMANDS";
pub(crate) const PALETTE_ICON: Icon = Icon::ChevronRight;
pub(crate) const THEMES_TITLE: &str = "CHANGE THEME";
pub(crate) const THEMES_ICON: Icon = Icon::Palette;
pub(crate) const THEME_IN_USE: &str = "in use";
pub(crate) const HISTORY_KEYS: &str =
    "\u{2191} \u{2193} to navigate    enter to run    esc to dismiss    ctrl R to search";
pub(crate) const SEARCH_KEYS: &str =
    "\u{2191} \u{2193} to navigate    enter to run    esc to dismiss";
// In a command of several lines, which has one row there.
pub(crate) const A_LINE_END: &str = "\u{21b5}";

// What a tab's menu offers, in Matt's words (2026-12-28).
pub(crate) const TAB_COPY_BRANCH: &str = "Copy branch";
pub(crate) const TAB_COPY_TITLE: &str = "Copy pane title";
pub(crate) const TAB_COPY_FOLDER: &str = "Copy working directory";
pub(crate) const TAB_CLOSE: &str = "Close tab";
pub(crate) const TAB_CLOSE_OTHERS: &str = "Close other tabs";
pub(crate) const TAB_CLOSE_ABOVE: &str = "Close tabs above";
pub(crate) const TAB_CLOSE_BELOW: &str = "Close tabs below";

// And a block's: the two it shares with a tab's say the same.
pub(crate) const BLOCK_COPY_COMMAND: &str = "Copy command";
pub(crate) const BLOCK_COPY_OUTPUT: &str = "Copy output";
pub(crate) const BLOCK_COPY_BOTH: &str = "Copy command and output";
pub(crate) const BLOCK_RUN_AGAIN: &str = "Run again";
pub(crate) const BLOCK_COPY_FOLDER: &str = TAB_COPY_FOLDER;
pub(crate) const BLOCK_COPY_BRANCH: &str = TAB_COPY_BRANCH;
// What a pick there says where it could not copy all it was asked for: the
// old Flux's words.
pub(crate) const BLOCK_GONE: &str = "that block is gone";
pub(crate) const BLOCK_EMPTY: &str = "nothing to copy";
pub(crate) const BLOCK_LOST_ITS_START: &str = "the start of this block is no longer kept";
// And why a block's line was not put back in the box.
pub(crate) const BLOCK_NONE_TO_COPY: &str = "no block to copy from";
pub(crate) const BLOCK_NONE_TO_RUN: &str = "no block to run again";
pub(crate) const BLOCK_COMMAND_RUNS: &str = "a command is running";
pub(crate) const BLOCK_NO_BOX: &str = "this pane has no input box";
pub(crate) const BLOCK_LINE_NOT_KEPT: &str = "Flux kept no line for that command";
pub(crate) const BLOCK_LINE_TOO_LONG: &str = "that command is too long for the input box";
// And why a pane was not cleared: `BLOCK_COMMAND_RUNS` is one more.
pub(crate) const CLEAR_FULL_SCREEN: &str = "a program has the whole pane";
pub(crate) const CLEAR_NO_PROMPT: &str = "the shell is not at a prompt";
pub(crate) const CLEAR_NO_SHELL: &str = "there is no shell here to clear";

// Beside each thing a list on the settings page offers.
pub(crate) const CHOICE_ICON: Icon = Icon::Palette;
// A list of more than this is searched: the fonts installed are hundreds.
pub(crate) const LIST_SEARCHED_PAST: usize = 9;
pub(crate) const LIST_KEYS: &str = "\u{2191} \u{2193} to navigate    enter to pick    esc to close";
pub(crate) const LIST_PLACEHOLDER: &str = "type to search";

// The old Flux's words on the card beside a menu's row: what the row is, with
// its size or how many it holds after the mark, and when it changed.
pub(crate) const DETAIL_FILE: &str = "File";
pub(crate) const DETAIL_FOLDER: &str = "Directory";
pub(crate) const DETAIL_LINK: &str = "Link";
pub(crate) const DETAIL_LINK_TO: &str = "Link to ";
pub(crate) const DETAIL_OTHER: &str = "Special";
pub(crate) const DETAIL_GONE: &str = "No longer there";
pub(crate) const DETAIL_UNREAD: &str = "Cannot be read";
pub(crate) const DETAIL_BETWEEN: &str = " \u{b7} ";
pub(crate) const DETAIL_CHANGED: &str = "Changed ";
pub(crate) const DETAIL_EMPTY: &str = "empty";
pub(crate) const DETAIL_ITEM: &str = "item";
pub(crate) const DETAIL_ITEMS: &str = "items";
pub(crate) const BYTE: &str = "byte";
pub(crate) const BYTES: &str = "bytes";
// A size is said in thousands, as a Mac's Finder says it.
pub(crate) const STEP_OF_SIZE: u64 = 1_000;
pub(crate) const SIZE_UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
// As `ls -l` writes who may read, write and run a file: its owner, its group
// and everyone else, and the mark for one who may not.
pub(crate) const WHO_MAY: &str = "rwxrwxrwx";
pub(crate) const MAY_NOT: char = '-';
