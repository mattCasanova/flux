pub(crate) const VERSION: &str = "version";
// The file a change is written in before it takes the real one's
// name: this, then the process's number, after the real name.
pub(crate) const PARTIAL: &str = ".partial-";
pub(crate) const WRITER_THREAD: &str = "flux-file-writer";
pub(crate) const BYTE_ORDER_MARK: char = '\u{feff}';
// A file that does not say is the first format there was, as in the
// old Flux.
pub(crate) const FIRST_VERSION: i64 = 1;
