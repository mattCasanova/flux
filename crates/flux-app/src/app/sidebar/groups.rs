//! The sidebar's rows, from the tabs and their groups: what each row
//! is, and which rows the open group's box holds. The rows drawn and
//! what a pressed row stands for both come from [`plan`], so the two
//! cannot drift apart.

use std::ops::Range;

use flux_renderer::{GroupRow, TabStatus};

use super::facts::{status_of, strongest};
use crate::app::App;
use crate::keys::Action;
use crate::mux::{GroupView, MuxState, Tab};

/// What a row stands for, kept from one draw to the next: how a
/// pressed row is held to the tabs as they are now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowOf {
    /// A tab's row, by the tab's id.
    Tab(u64),
    /// A group's row, by the group's place among the groups.
    Group(usize),
}

/// One row of the sidebar, as the tabs and groups stand.
pub(super) enum Shown<'a> {
    Tab {
        /// Its place among all the tabs.
        index: usize,
        tab: &'a Tab,
        /// Its place in the group in front, which a go-to-tab key
        /// reaches; `None` for a page.
        place: Option<usize>,
    },
    Group {
        /// Its place among the groups.
        k: usize,
        group: GroupView<'a>,
        /// It is the group in front: its row heads the box.
        open: bool,
    },
}

impl Shown<'_> {
    /// What the row stands for.
    pub(super) const fn row_of(&self) -> RowOf {
        match self {
            Self::Tab { tab, .. } => RowOf::Tab(tab.id),
            Self::Group { k, .. } => RowOf::Group(*k),
        }
    }
}

/// The sidebar's rows, top to bottom, and the rows the open group's
/// box holds: its own row first, then its tabs'.
pub(super) struct Plan<'a> {
    pub(super) rows: Vec<Shown<'a>>,
    pub(super) open_box: Option<Range<usize>>,
}

/// The sidebar's rows for the tabs and groups of `mux`. With one group
/// and no name (or none), a row for each tab in order, as before there
/// were groups. Otherwise a row for each group, the open group's tabs
/// after its row and with it in its box, then the pages, after every
/// group and outside the box.
pub(super) fn plan(mux: &MuxState) -> Plan<'_> {
    let groups = mux.groups();
    let open = mux.open_group();
    let open_tabs = open
        .and_then(|k| groups.get(k))
        .map(|group| group.tabs.clone());
    let tab_row = |index, tab| tab_row(open_tabs.as_ref(), index, tab);
    if groups.len() < 2 && groups.iter().all(|group| group.name.is_none()) {
        let rows = mux.tabs.iter().enumerate();
        return Plan {
            rows: rows.map(|(index, tab)| tab_row(index, tab)).collect(),
            open_box: None,
        };
    }
    let mut rows = Vec::new();
    let mut open_box = None;
    for (k, group) in groups.into_iter().enumerate() {
        let (start, tabs) = (rows.len(), group.tabs.clone());
        let is_open = open == Some(k);
        rows.push(Shown::Group {
            k,
            group,
            open: is_open,
        });
        if is_open {
            for index in shells(mux, tabs) {
                rows.extend(mux.tabs.get(index).map(|tab| tab_row(index, tab)));
            }
            open_box = Some(start..rows.len());
        }
    }
    let pages = mux.tabs.iter().enumerate();
    let pages = pages.filter(|(_, tab)| tab.page().is_some());
    rows.extend(pages.map(|(index, tab)| tab_row(index, tab)));
    Plan { rows, open_box }
}

/// The row of `tab`, at `index` among the tabs, with its place in the
/// group in front if it is a shell of that group (whose tabs are at
/// `open_tabs`).
fn tab_row<'a>(open_tabs: Option<&Range<usize>>, index: usize, tab: &'a Tab) -> Shown<'a> {
    let place = open_tabs
        .filter(|tabs| tabs.contains(&index) && tab.page().is_none())
        .map(|tabs| index - tabs.start);
    Shown::Tab { index, tab, place }
}

/// The places of the shells among `tabs`, a group's places. A page or
/// a place past the list there is the mux's mistake: it is said, and
/// left out, so that no page is ever inside the box (the pages have
/// their rows after the groups').
fn shells(mux: &MuxState, tabs: Range<usize>) -> impl Iterator<Item = usize> + '_ {
    tabs.filter(|index| match mux.tabs.get(*index) {
        Some(tab) if tab.page().is_none() => true,
        Some(tab) => {
            log::error!(
                "tab {} at {index} is a page inside a group; its row is with the pages",
                tab.id
            );
            false
        }
        None => {
            log::error!(
                "a group holds the tab at {index}, and there are {} tabs",
                mux.tabs.len()
            );
            false
        }
    })
}

impl App {
    /// Group `k`'s row: its name, or "Group" and its number until it
    /// has one; how many tabs it holds; for a closed group the
    /// strongest mark among its tabs (the open group's tabs show their
    /// own); and the key that brings it forward.
    pub(super) fn group_row(
        &self,
        k: usize,
        group: &GroupView<'_>,
        open: bool,
        now: std::time::Instant,
    ) -> GroupRow {
        let name = match group.name {
            Some(name) => name.to_string(),
            None => format!("Group {}", k + 1),
        };
        GroupRow {
            name,
            count: group.tabs.len(),
            mark: if open {
                TabStatus::Idle
            } else {
                self.closed_mark(group, now)
            },
            hint: self.row_hint(Action::GROUPS.get(k).copied()),
        }
    }

    /// The strongest mark among `group`'s tabs at `now`.
    fn closed_mark(&self, group: &GroupView<'_>, now: std::time::Instant) -> TabStatus {
        let Some(tabs) = self.term.mux.tabs.get(group.tabs.clone()) else {
            log::error!(
                "a group holds the tabs at {:?}, and there are {}: it shows no mark",
                group.tabs,
                self.term.mux.tabs.len()
            );
            return TabStatus::Idle;
        };
        strongest(tabs.iter().map(|tab| status_of(tab, now)))
    }
}
