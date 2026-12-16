//! One file's diff, as git prints it in the unified format.
//!
//! A diff is one or more parts, each opened by `diff --git`. A part
//! has header lines (`old mode`, `new file mode`, `rename from`,
//! `index`, `---`, `+++`, `Binary files … differ`) and then hunks.
//! A hunk opens with `@@ -old +new @@` and the text of the function
//! it is in; its lines start with a space (in both files), `-` (in
//! the old only) or `+` (in the new only), and as many come as the
//! header's two counts say. `\ No newline at end of file` marks the
//! line before it.

mod header;
mod hunk;

use std::fmt;

use super::records::{self, End, Unread};

/// How many lines of hunks are kept. Past it the lines are counted
/// and left out: a lockfile or generated code is read in an editor.
pub(crate) const MOST_LINES: usize = 2_000;

const WHAT: &str = "a diff";

/// One file's diff.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FileDiff {
    /// One for each `diff --git` git printed: none when nothing
    /// changed, two when a file became a link or a link a file (git
    /// prints the one removed and the other added).
    pub(crate) parts: Vec<Part>,
    /// Lines added, in all the hunks git printed, kept or not.
    pub(crate) added: usize,
    /// Lines removed, in all the hunks git printed, kept or not.
    pub(crate) removed: usize,
    /// Lines of hunks past [`MOST_LINES`], counted and not kept.
    pub(crate) left_out: usize,
    /// git printed more than Flux reads: what is here is its start,
    /// and the counts are of that start.
    pub(crate) cut: bool,
}

/// What git printed under one `diff --git`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) file: FileChange,
    /// The mode before and after, when it changed.
    pub(crate) mode: Option<(Mode, Mode)>,
    /// How alike the two files are, in percent, for a rename or a
    /// copy.
    pub(crate) similarity: Option<usize>,
    pub(crate) body: Body,
}

/// What happened to the file as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileChange {
    /// Its lines, its mode, or both.
    Changed,
    /// It is new, with this mode.
    Added(Mode),
    /// It is gone; it had this mode.
    Deleted(Mode),
    Renamed,
    Copied,
}

/// A file's mode: `100644` a file, `100755` a program, `120000` a
/// link, `160000` a submodule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mode(pub(crate) u32);

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:06o}", self.0)
    }
}

/// The lines of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    /// No lines: only the mode changed, or the file is empty.
    Nothing,
    /// git does not show the lines of a binary file.
    Binary,
    Hunks(Vec<Hunk>),
}

/// A run of changed lines with the lines around them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub(crate) old: Span,
    pub(crate) new: Span,
    /// The text after the second `@@`: the line git took for the
    /// start of the function the hunk is in. Often empty.
    pub(crate) function: String,
    /// Its lines, as many as are kept (see [`MOST_LINES`]).
    pub(crate) lines: Vec<Line>,
}

/// Where a hunk is in one file: its first line and how many lines.
/// A hunk with no lines on a side starts after the line `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) start: usize,
    pub(crate) count: usize,
}

/// One line of a hunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) kind: Kind,
    /// Its number in the old file, if it is there.
    pub(crate) old: Option<usize>,
    /// Its number in the new file, if it is there.
    pub(crate) new: Option<usize>,
    /// The line, without its mark, its newline or a carriage return
    /// before the newline.
    pub(crate) text: String,
    /// Some bytes were not UTF-8 and show as U+FFFD.
    pub(crate) lossy: bool,
    /// It ended with a carriage return, which `text` leaves out.
    pub(crate) crlf: bool,
    /// The file ends after it with no newline.
    pub(crate) no_newline: bool,
}

/// Which file a line is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Both: a line around the change.
    Context,
    /// The new only.
    Added,
    /// The old only.
    Removed,
}

/// Read one file's diff. A line Flux does not understand is an error
/// that names it.
pub(crate) fn parse(bytes: &[u8], end: End) -> Result<FileDiff, Unread> {
    let mut reader = hunk::Reader::default();
    let lines = records::split(bytes, b'\n', end, WHAT)?;
    for (at, line) in lines.iter().enumerate() {
        reader
            .read(line)
            .map_err(|why| Unread::new(WHAT, at + 1, line, why))?;
    }
    reader
        .finish(end)
        .map_err(|why| Unread::new(WHAT, lines.len(), b"", why))
}
