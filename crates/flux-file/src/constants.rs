pub(crate) const VERSION: &str = "version";
// The file a change is written in before it takes the real one's
// name: this, then the process's number, after the real name.
pub(crate) const PARTIAL: &str = ".partial-";
// What a private file and its folders are to everyone but the
// person whose they are: nothing.
pub(crate) const PRIVATE_FILE: u32 = 0o600;
pub(crate) const PRIVATE_FOLDER: u32 = 0o700;
pub(crate) const PERMISSIONS: u32 = 0o777;
pub(crate) const WRITER_THREAD: &str = "flux-file-writer";
pub(crate) const BYTE_ORDER_MARK: char = '\u{feff}';
// A file that does not say is the first format there was, as in the
// old Flux.
pub(crate) const FIRST_VERSION: i64 = 1;

// Where an error says a key under no table is.
pub(crate) const TOP: &str = "at the top of the file";
