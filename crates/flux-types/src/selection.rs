//! A cell position in a pane's grid.
//!
//! Text selection itself lives in the terminal (alacritty's
//! content-anchored selection, which survives scrolling); the app only
//! needs to name the cell under the pointer.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CellPos {
    pub col: usize,
    pub row: usize,
}
