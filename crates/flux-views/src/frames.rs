use std::collections::HashMap;
use std::fmt;
use std::hash::BuildHasher;
use std::time::Instant;

use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;

use crate::row_says::RowSays;

// What each pane's shell shows, by the pane's id, and what a tab's shells
// do, for its row: all the views ask of whoever keeps the shells, as
// `Measure` is all they ask of the renderer. A pane there is nothing for
// is drawn empty. Whether that should ever be is its keeper's to know, and
// to say: a view is built for one draw and could only say it at every one.
pub trait Frames: fmt::Debug {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame>;
    // When the command that runs in a pane was first seen to. A shell
    // does not say, so it is no part of its frame.
    fn running_since(&self, pane: PaneId) -> Option<Instant>;
    // Asked once a row at each draw.
    fn row(&self, tab: &Tab) -> RowSays;
}

// Frames made by hand, as a test's are.
impl<S: BuildHasher> Frames for HashMap<PaneId, PaneFrame, S> {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame> {
        self.get(&pane)
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    // A frame says nothing of its tab.
    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
    }
}
