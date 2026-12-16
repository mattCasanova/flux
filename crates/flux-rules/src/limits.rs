//! The numbers the rules hold the source to. They only go down: the
//! tripwire (`tripwire.rs`) refuses a change that raises one or
//! takes one away without saying so in `loosened.md`.

/// The most lines in one file, its tests included. A file is one
/// subject, read in a sitting; its tests, when they are long, go in
/// a file of their own.
pub(crate) const MOST_LINES: usize = 500;

/// The most characters in one line. rustfmt keeps code to 100; what
/// it cannot break (a long string, a long comment) stops here, so a
/// line cannot hold a file's worth of code.
pub(crate) const MOST_COLUMNS: usize = 250;
