use std::time::Instant;

use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;
use flux_views::{BoxMenu, BoxShown, FootSays, Frames, PageShown, RowSays};

use super::Contents;
use crate::page::Page;
use crate::pane_content::PaneContent;

// `keep` gives every open pane its content before anything is drawn,
// so a pane asked for with none is a way of changing the tabs that
// did not end in `keep`. A page's pane has none, and that is no slip.
fn drawn(contents: &Contents, pane: PaneId) -> Option<&PaneContent> {
    let content = contents.panes.get(&pane);
    let missed = content.is_none() && !contents.pages.contains_key(&pane);
    if missed && contents.missed.borrow_mut().insert(pane) {
        log::error!(
            "{pane:?} is drawn and nothing fills it: it is drawn empty, and this is said once"
        );
    }
    content
}

// Whether the program in a pane has the whole of it, and no prompt. A
// page's pane has no program.
pub(crate) fn has_the_whole_screen(contents: &Contents, pane: PaneId) -> bool {
    let content = contents.panes.get(&pane);
    content.is_some_and(PaneContent::has_the_whole_screen)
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

    // The words of the pane in focus, and the strongest of the dots and
    // of the bars.
    fn row(&self, tab: &Tab) -> RowSays {
        let says = |pane| drawn(self, pane).map_or_default(PaneContent::says);
        let of_each: Vec<RowSays> = tab.pane_ids().into_iter().map(says).collect();
        RowSays {
            dot: of_each.iter().map(|pane| pane.dot).max().flatten(),
            bar: of_each.iter().map(|pane| pane.bar).max().flatten(),
            ..says(tab.focus())
        }
    }

    fn foot(&self, pane: PaneId) -> FootSays {
        drawn(self, pane).map_or_default(PaneContent::foot)
    }

    fn page(&self, pane: PaneId) -> Option<PageShown<'_>> {
        self.pages.get(&pane).map(Page::shown)
    }
}
