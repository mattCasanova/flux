use std::path::{Path, PathBuf};

use crate::constants::{MAX_PANES_PER_TAB, MAX_TABS, RATIO_RANGE};
use crate::error::BadLayout;
use crate::pane::{Pane, PaneId};
use crate::tab::{Tab, TabId};
use crate::tree::{Axis, Node};

// A picture of the tabs, ported from the old Flux's: their order, which
// is in front, how each one's room is shared, and the folder each pane is
// in. Plain data, so whoever keeps it between two runs can write it down
// and read it back. What fills a pane is no part of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    // Its place in `tabs`.
    pub current: usize,
    pub tabs: Vec<TabLayout>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabLayout {
    // The pane with the focus, counted as the tree lists them: left to
    // right and top to bottom.
    pub focus: usize,
    pub root: NodeLayout,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeLayout {
    Pane {
        folder: Option<PathBuf>,
    },
    Split {
        axis: Axis,
        // The first side's share of the room.
        ratio: f32,
        first: Box<Self>,
        second: Box<Self>,
    },
}

impl TabLayout {
    // The most panes one may have, for whoever reads a picture from a
    // file to stop at: no tree of so many panes is deeper.
    pub const MOST_PANES: usize = MAX_PANES_PER_TAB;
}

impl NodeLayout {
    // None where it has more panes than a tab may. A tree deeper than
    // that number has more, and is not walked to its end: a picture is
    // read from a file, and one made to be bottomless must not be
    // followed down.
    fn pane_count(&self, deep: usize) -> Option<usize> {
        if deep >= MAX_PANES_PER_TAB {
            return None;
        }
        let count = match self {
            Self::Pane { .. } => 1,
            Self::Split { first, second, .. } => first
                .pane_count(deep + 1)?
                .checked_add(second.pane_count(deep + 1)?)?,
        };
        (count <= MAX_PANES_PER_TAB).then_some(count)
    }

    // A share that no drag could leave: outside it a pane is too thin
    // to see or to take hold of, and no number at all gives it no room.
    fn bad_share(&self) -> Option<f32> {
        let Self::Split {
            ratio,
            first,
            second,
            ..
        } = self
        else {
            return None;
        };
        let (least, most) = RATIO_RANGE;
        if !(least..=most).contains(ratio) {
            return Some(*ratio);
        }
        first.bad_share().or_else(|| second.bad_share())
    }
}

impl Layout {
    // The picture less one of its tabs, for a tab that is not to come
    // back. The tab that takes its place in the list is in front where
    // it was, else the new last, as when a tab closes. None where it was
    // the only one; a tab the picture has not is an error in the log, and
    // the picture is as it was.
    #[must_use]
    pub fn without_tab(mut self, tab: usize) -> Option<Self> {
        if tab >= self.tabs.len() {
            log::error!(
                "a picture of {} tabs is asked to leave out tab {tab}: it is left as it is",
                self.tabs.len()
            );
            return Some(self);
        }
        self.tabs.remove(tab);
        let last = self.tabs.len().checked_sub(1)?;
        if self.current > tab {
            self.current -= 1;
        }
        self.current = self.current.min(last);
        Some(self)
    }

    // Everything `Mux::restored` relies on, so it never has to guess.
    pub fn check(&self) -> Result<(), BadLayout> {
        let tabs = self.tabs.len();
        if tabs == 0 {
            return Err(BadLayout::NoTabs);
        }
        if tabs > MAX_TABS {
            return Err(BadLayout::TooManyTabs { tabs });
        }
        if self.current >= tabs {
            return Err(BadLayout::NoSuchTab {
                current: self.current,
                tabs,
            });
        }
        for (tab, layout) in self.tabs.iter().enumerate() {
            let Some(panes) = layout.root.pane_count(0) else {
                return Err(BadLayout::TooManyPanes { tab });
            };
            if layout.focus >= panes {
                return Err(BadLayout::NoSuchPane {
                    tab,
                    focus: layout.focus,
                    panes,
                });
            }
            if let Some(ratio) = layout.root.bad_share() {
                return Err(BadLayout::BadShare { tab, ratio });
            }
        }
        Ok(())
    }
}

pub(crate) fn of_tab(tab: &Tab) -> TabLayout {
    let focus = tab.focus();
    let place = tab.pane_ids().iter().position(|id| *id == focus);
    TabLayout {
        focus: place.unwrap_or_else(|| {
            log::error!(
                "tab {:?} has its focus on {focus:?}, which is not in its room: its first pane is pictured with the focus",
                tab.id()
            );
            0
        }),
        root: of_node(tab.tree(), tab),
    }
}

fn of_node(node: &Node, tab: &Tab) -> NodeLayout {
    match node {
        Node::Pane(id) => NodeLayout::Pane {
            folder: tab.pane(*id).and_then(Pane::folder).map(Path::to_path_buf),
        },
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => NodeLayout::Split {
            axis: *axis,
            ratio: *ratio,
            first: Box::new(of_node(first, tab)),
            second: Box::new(of_node(second, tab)),
        },
    }
}

// A tab as the picture has it, each pane new and numbered from
// `next_pane` on. The picture has passed `Layout::check`.
pub(crate) fn tab_of(id: TabId, layout: &TabLayout, next_pane: &mut u64) -> Tab {
    let mut panes = Vec::new();
    let tree = node_of(&layout.root, &mut panes, next_pane);
    let focus = panes.get(layout.focus).map_or_else(
        || {
            let first = tree.first_pane();
            log::error!(
                "a pictured tab has its focus on pane {}, which it has not: {first:?} is given the focus",
                layout.focus
            );
            first
        },
        Pane::id,
    );
    Tab::from_parts(id, panes, tree, focus)
}

fn node_of(layout: &NodeLayout, panes: &mut Vec<Pane>, next_pane: &mut u64) -> Node {
    match layout {
        NodeLayout::Pane { folder } => {
            let id = PaneId(*next_pane);
            *next_pane += 1;
            panes.push(Pane::new(id, folder.clone()));
            Node::Pane(id)
        }
        NodeLayout::Split {
            axis,
            ratio,
            first,
            second,
        } => Node::Split {
            axis: *axis,
            ratio: *ratio,
            first: Box::new(node_of(first, panes, next_pane)),
            second: Box::new(node_of(second, panes, next_pane)),
        },
    }
}
