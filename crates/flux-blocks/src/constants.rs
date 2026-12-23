// The narrowest a line is wrapped at: a wide character takes two
// cells, and no screen is narrower.
pub(crate) const LEAST_WIDTH: u16 = 2;

// How many cells a character takes, by whether it is a wide one.
pub(crate) const ORDINARY_CELLS: usize = 1;
pub(crate) const WIDE_CELLS: usize = 2;
