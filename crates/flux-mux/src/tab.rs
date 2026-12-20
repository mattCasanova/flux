use std::path::Path;

use crate::pane::Pane;

// A tab's own, kept while others open, close and move: its place in
// the list is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(pub(crate) u64);

// One pane until panes split (step 13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    id: TabId,
    pane: Pane,
}

impl Tab {
    pub(crate) const fn new(id: TabId, pane: Pane) -> Self {
        Self { id, pane }
    }

    #[must_use]
    pub const fn id(&self) -> TabId {
        self.id
    }

    #[must_use]
    pub const fn pane(&self) -> &Pane {
        &self.pane
    }

    // Until a person can name a tab, it is called by its pane.
    #[must_use]
    pub fn title(&self, home: Option<&Path>) -> String {
        self.pane.title(home)
    }
}
