use std::time::Instant;

use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;
use flux_views::{BoxMenu, BoxShown, FootSays, Frames, PageShown, RowSays};

use super::Contents;
use crate::pane_content::PaneContent;

// `keep` gives every open pane its content before anything is drawn,
// so a pane asked for with none is a way of changing the tabs that
// did not end in `keep`.
fn drawn(contents: &Contents, pane: PaneId) -> Option<&PaneContent> {
    let content = contents.panes.get(&pane);
    if content.is_none() && contents.missed.borrow_mut().insert(pane) {
        log::error!(
            "{pane:?} is drawn and nothing fills it: it is drawn empty, and this is said once"
        );
    }
    content
}

impl Frames for Contents {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame> {
        drawn(self, pane).map(PaneContent::frame)
    }

    fn input_box(&self, pane: PaneId) -> Option<BoxShown<'_>> {
        self.panes.get(&pane)?.input_box()
    }

    fn menu(&self, pane: PaneId) -> Option<BoxMenu<'_>> {
        self.panes.get(&pane)?.menu()
    }

    fn running_since(&self, pane: PaneId) -> Option<Instant> {
        self.panes.get(&pane)?.running_since()
    }

    // The words of the pane in focus, and the strongest of the dots.
    fn row(&self, tab: &Tab) -> RowSays {
        let says = |pane| drawn(self, pane).map_or_default(PaneContent::says);
        let dots = tab.pane_ids().into_iter().map(|pane| says(pane).dot);
        RowSays {
            dot: dots.max().flatten(),
            ..says(tab.focus())
        }
    }

    fn foot(&self, pane: PaneId) -> FootSays {
        drawn(self, pane).map_or_default(PaneContent::foot)
    }

    // No pane holds a page yet: every one has a shell.
    fn page(&self, _: PaneId) -> Option<PageShown<'_>> {
        None
    }
}
