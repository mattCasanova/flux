// The format of the file. A file with another number is refused:
// guessing at a newer one could open the wrong thing.
pub(crate) const VERSION: i64 = 1;
// The old Flux's: the largest file read. A real one is a few
// kilobytes, and a shell can report a folder of any length.
pub(crate) const MOST_BYTES: usize = 1024 * 1024;

// The session's files, in its folder. The layout; the layout while it
// is being loaded; one that could not be used, kept for a look; and
// the file whose lock says which Flux owns the rest.
pub(crate) const LAST: &str = "last.toml";
pub(crate) const LOADING: &str = "last.toml.loading";
pub(crate) const BAD: &str = "last.toml.bad";
pub(crate) const LOCK: &str = "owner.lock";
// A layout lists the folders a person works in: nobody else reads it.
pub(crate) const PRIVATE_FILE: u32 = 0o600;
pub(crate) const PRIVATE_FOLDER: u32 = 0o700;

pub(crate) const SAVER_THREAD: &str = "flux-session-saver";

// The file's words.
pub(crate) const VERSION_KEY: &str = "version";
pub(crate) const CURRENT: &str = "current_tab";
pub(crate) const TABS: &str = "tabs";
pub(crate) const FOCUS: &str = "focus";
pub(crate) const ROOT: &str = "root";
pub(crate) const KIND: &str = "kind";
pub(crate) const PANE: &str = "pane";
pub(crate) const SPLIT: &str = "split";
pub(crate) const FOLDER: &str = "folder";
pub(crate) const AXIS: &str = "axis";
pub(crate) const ACROSS: &str = "across";
pub(crate) const DOWN: &str = "down";
pub(crate) const RATIO: &str = "ratio";
pub(crate) const FIRST: &str = "first";
pub(crate) const SECOND: &str = "second";

// What an error says a line was to hold.
pub(crate) const A_WHOLE_NUMBER: &str = "a whole number from 0 up";
pub(crate) const A_NUMBER_WITH_A_POINT: &str = "a number with a point";
pub(crate) const TEXT: &str = "text";
pub(crate) const A_TABLE: &str = "a table";
pub(crate) const A_LIST_OF_TABLES: &str = "a list of tables";
pub(crate) const A_KIND: &str = "\"pane\" or \"split\"";
pub(crate) const AN_AXIS: &str = "\"across\" or \"down\"";
