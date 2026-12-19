//! A cell position in a pane's grid.
//!
//! Text selection itself lives in the terminal (alacritty's
//! content-anchored selection, which survives scrolling); the app only
//! needs to name the cell under the pointer.

/// A cell in a pane's grid, counted from 0 at the top-left of what
/// the pane shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CellPos {
    /// Column, 0 at the left.
    pub col: usize,
    /// Row, 0 at the top.
    pub row: usize,
}
