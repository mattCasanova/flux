use std::time::Instant;

use flux_font::{CellPixels, Measure};
use flux_mux::PaneId;
use flux_theme::Theme;

// What a keep is handed with the tabs and the room they lie in, one
// value with a name for each thing: who measures the cell in
// points, who says it in pixels, and the theme. It is made where
// the panes are kept (`router/panes.rs`), at each keep, of what the
// state then holds, so one thing more for a keep is a field here.
//
// The theme is the state's own, lent: these contents keep no color
// of it, so there is nothing to bring back in step when one is
// changed. A shell that runs is not told a new theme: nothing changes
// one yet, and the step that does adds that telling, as `tell` tells
// a size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeepWith<'a> {
    pub(crate) text: &'a dyn Measure,
    pub(crate) pixels: &'a dyn CellPixels,
    pub(crate) theme: &'a Theme,
    // The pane that has the keyboard, if one has (`keys.rs`,
    // `has_keyboard`).
    pub(crate) has_keyboard: Option<PaneId>,
    pub(crate) now: Instant,
}
