// A place in what a terminal keeps of its program's output: a line,
// by the line's number, and how many cells into that line. A
// line's number is its own for as long as it is kept, so a place
// stays true while the oldest lines go. Cells, and not rows, into
// the line, so it is still in the same text once the line is
// wrapped at another width.
//
// Places are in the order of what they are places in: an earlier
// line first, and in one line the fewer cells in.
//
// It is made only by asking for one (`ViewTop::place`, `InView::starts`), or
// one further on in its line, and read by handing it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub(crate) line: usize,
    pub(crate) cells: usize,
}

impl Place {
    pub(crate) const fn new(line: usize, cells: usize) -> Self {
        Self { line, cells }
    }

    // The start of the line after its own.
    pub(crate) const fn next_line(self) -> Self {
        Self::new(self.line + 1, 0)
    }

    // As many cells further into its line.
    #[must_use]
    pub const fn further(self, cells: usize) -> Self {
        Self::new(self.line, self.cells + cells)
    }
}
