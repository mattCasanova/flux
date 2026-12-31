// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod blocks;
mod cell_fill;
mod cell_grid;
mod cell_pixels;
mod clip;
mod helpers;
mod icons;
mod kept;
mod lines;
mod rects;
mod terminal_cell;
mod text;
mod wide;
