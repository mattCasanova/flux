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

use super::records::{self, End, Unread};

/// How many lines of hunks are kept. Past it the lines are counted
/// and left out: a lockfile or generated code is read in an editor.
pub const MOST_LINES: usize = 2_000;

/// The most bytes of one line kept: a minified file can be one line
/// of megabytes. A hunk's function text longer than this is refused:
/// git writes 80 bytes of it at most.
const LINE_BYTES: usize = 4_096;

const WHAT: &str = "a diff";

/// One file's diff.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDiff {
    /// One for each `diff --git` git printed: none when nothing
    /// changed, two when a file became a link or a link a file (git
    /// prints the one removed and the other added).
    pub parts: Vec<Part>,
    /// Lines added, in all the hunks git printed, kept or not.
    pub added: usize,
    /// Lines removed, in all the hunks git printed, kept or not.
    pub removed: usize,
    /// Lines of hunks not kept: those past [`MOST_LINES`] and, where
    /// git's output was cut inside a hunk, the fewest its header says
    /// were still to come. Never 0 when a hunk is [`Hunk::cut`].
    pub left_out: usize,
    /// git printed more than Flux reads: what is here is its start,
    /// and the counts are of that start. Nothing after the last line
    /// kept is known, its `\ No newline at end of file` included: its
    /// `no_newline` of false then says nothing.
    pub cut: bool,
}

impl FileDiff {
    /// Whether Flux holds all git gave: its output not cut, no line of
    /// a hunk left out, no hunk left out (one that opened past
    /// [`MOST_LINES`] is counted in `left_out` and nowhere else), and
    /// no line cut short. The page asks this, and not each flag.
    #[must_use]
    pub fn whole(&self) -> bool {
        !self.cut && self.left_out == 0 && !self.parts.iter().any(Part::has_a_cut_line)
    }
}

/// What git printed under one `diff --git`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// What happened to the file as a whole.
    pub file: FileChange,
    /// The mode before and after, when it changed.
    pub mode: Option<(Mode, Mode)>,
    /// How alike the two files are, in percent, for a rename or a
    /// copy.
    pub similarity: Option<usize>,
    /// Its lines, or why there are none.
    pub body: Body,
}

impl Part {
    fn has_a_cut_line(&self) -> bool {
        match &self.body {
            Body::Hunks(hunks) => hunks
                .iter()
                .any(|hunk| hunk.lines.iter().any(|line| line.cut)),
            Body::Nothing | Body::Binary => false,
        }
    }
}

/// What happened to the file as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChange {
    /// Its lines, its mode, or both.
    Changed,
    /// It is new, with this mode.
    Added(Mode),
    /// It is gone; it had this mode.
    Deleted(Mode),
    /// It has a new path (`rename from`, `rename to`).
    Renamed,
    /// It is a copy of another (`copy from`, `copy to`).
    Copied,
}

/// A file's mode: `100644` a file, `100755` a program, `120000` a
/// link, `160000` a submodule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode(pub u32);

/// The lines of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// No lines: only the mode changed, or the file is empty.
    Nothing,
    /// git does not show the lines of a binary file.
    Binary,
    /// Its hunks, in order.
    Hunks(Vec<Hunk>),
}

/// A run of changed lines with the lines around them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// Where it is in the old file.
    pub old: Span,
    /// Where it is in the new file.
    pub new: Span,
    /// The text after the second `@@`: the start (80 bytes at most) of
    /// the line git took for the start of the function the hunk is
    /// in. Often empty.
    pub function: String,
    /// Its lines, as many as are kept (see [`MOST_LINES`]).
    pub lines: Vec<Line>,
    /// It holds fewer lines than git gave it: the most lines were kept
    /// before its end, or git's output was cut inside it. Draw its
    /// `lines`, never as many as its spans count. It is for showing
    /// only: never make it into a patch for git.
    pub cut: bool,
}

/// Where a hunk is in one file: its first line and how many lines.
/// A hunk with no lines on a side starts after the line `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// Its first line's number, from 1.
    pub start: usize,
    /// How many lines it has in that file.
    pub count: usize,
}

/// One line of a hunk.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag says one way the shown line differs from git's bytes or its file's end, and any may hold with the others"
)]
pub struct Line {
    /// Which file it is in.
    pub kind: Kind,
    /// Its number in the old file, if it is there.
    pub old: Option<usize>,
    /// Its number in the new file, if it is there.
    pub new: Option<usize>,
    /// The line, without its mark, its newline or a carriage return
    /// before the newline.
    pub text: String,
    /// Some bytes were not UTF-8 and show as U+FFFD.
    pub lossy: bool,
    /// It ended with a carriage return, which `text` leaves out.
    pub crlf: bool,
    /// The file ends after it with no newline.
    pub no_newline: bool,
    /// It was longer than 4,096 bytes, and `text` is its start, cut
    /// where a character starts. Its text is for showing only: never
    /// hand it back to git.
    pub cut: bool,
}

/// Which file a line is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Both: a line around the change.
    Context,
    /// The new only.
    Added,
    /// The old only.
    Removed,
}

/// Read one file's diff.
///
/// # Errors
///
/// A line Flux does not understand, which the error names.
pub fn parse(bytes: &[u8], end: End) -> Result<FileDiff, Unread> {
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
