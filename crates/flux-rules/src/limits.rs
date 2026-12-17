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

// How many of each shape that may hide a dropped error shipped
// code holds today (`counts.rs`). A count may not go over its
// number, and when it falls under, the number is lowered to it.

/// `.ok()` calls.
pub(crate) const OK_CALLS: usize = 32;

/// `if let Ok(…) = …` with no `else`.
pub(crate) const IF_LET_OK_NO_ELSE: usize = 4;

/// `let Ok(…) = … else { … }` whose `else` logs nothing.
pub(crate) const LET_OK_ELSE_NO_LOG: usize = 3;

/// `unwrap_or_default()` calls.
pub(crate) const UNWRAP_OR_DEFAULTS: usize = 18;

/// `_ => {}` and `_ => ()` arms.
pub(crate) const EMPTY_CATCH_ALLS: usize = 11;

/// `.unwrap_or(…)` calls: a set value where an error or a `None`
/// was.
pub(crate) const UNWRAP_ORS: usize = 50;

/// `.map_or(…)` and `.map_or_else(…)` calls.
pub(crate) const MAP_ORS: usize = 34;

/// `let _name = …` bindings: a value held and never read. There
/// are none; one that must be (a guard held to the end of a block)
/// raises this and says why.
pub(crate) const UNDERSCORE_NAMED_LETS: usize = 0;

// How many pieces of global state shipped code holds today, each
// named in `globals.rs`.

/// Statics that can change: `static mut`, one in `thread_local!`,
/// or one whose type names a lock, a cell, a once or an atomic.
pub(crate) const GLOBAL_STATE: usize = 4;
