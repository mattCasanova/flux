//! Taking the picture: the tabs as they stand, their shells alone. A
//! surface is not part of what comes back at the next launch, and the
//! file has no word for one, so a tab is written as it would be with
//! its surfaces closed: the shells keep their ratios among themselves,
//! the focus is the shell in front, and a zoom is written only where
//! it zooms a shell over other shells.

use std::path::Path;

use super::groups::{self, GROUPS_VERSION};
use super::{LAYOUT_VERSION, Layout, NodeLayout, TabLayout};
use crate::{MuxState, PaneNode, Tab};

impl NodeLayout {
    /// The picture of `node`, its shells alone. A surface is written as
    /// nothing, and a split with nothing for one side as its other side
    /// alone: the shells keep their ratios among themselves, and the
    /// room a surface had goes back to them. `Ok(None)` for a node that
    /// holds no shell. The page, as the error, if one is anywhere in
    /// it: a page is not part of a saved layout, and there is no pane
    /// to write in its place.
    fn of(node: &PaneNode) -> Result<Option<Self>, crate::Page> {
        match node {
            PaneNode::Leaf(pane) => Ok(Some(Self::Pane {
                cwd: pane.folder().map(Path::to_path_buf),
            })),
            PaneNode::Surface(_) => Ok(None),
            PaneNode::Split {
                axis,
                ratio,
                first,
                second,
            } => Ok(match (Self::of(first)?, Self::of(second)?) {
                (Some(first), Some(second)) => Some(Self::Split {
                    axis: *axis,
                    ratio: *ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(side), None) | (None, Some(side)) => Some(side),
                (None, None) => None,
            }),
            PaneNode::Page(page) => Err(*page),
        }
    }
}

impl TabLayout {
    /// The picture of shell tab `tab`. `None`, and said so, when it
    /// has no true picture (a page among its panes, or no shell at
    /// all): it is left out sooner than written down wrong.
    fn of(tab: &Tab) -> Option<Self> {
        let root = match NodeLayout::of(&tab.root) {
            Ok(Some(root)) => root,
            Ok(None) => {
                log::error!(
                    "tab {} holds no shell; it is left out of the saved layout",
                    tab.id
                );
                return None;
            }
            Err(page) => {
                log::error!(
                    "tab {} has the {page:?} page among its panes; it is left out of the saved layout",
                    tab.id
                );
                return None;
            }
        };
        let ids = tab.root.ids();
        let front = tab
            .shell_in_front()
            .and_then(|pane| ids.iter().position(|id| *id == pane.id));
        Some(Self {
            // A shell tab always has a shell in front; were it not
            // so, say so and fall back to the first, which is at least
            // a pane that exists.
            focus: front.unwrap_or_else(|| {
                log::error!("tab {} focuses a pane it does not hold", tab.id);
                0
            }),
            zoomed: written_zoom(tab, ids.len()),
            name: tab.name.clone(),
            root,
        })
    }
}

/// Whether `tab`, of `shells` shells, is written zoomed: only a shell
/// zoomed over other shells. A zoomed surface is not written, and a
/// shell zoomed over surfaces alone would be a lone pane zoomed, which
/// `validate` refuses. A lone shell zoomed with no surface to hide
/// should not happen (zoom needs two leaves): it is said, and written
/// not zoomed.
fn written_zoom(tab: &Tab, shells: usize) -> bool {
    let shell_zoomed = tab.is_zoomed() && tab.visible_panes().len() == 1;
    if shell_zoomed && shells < 2 && tab.surfaces().is_empty() {
        log::error!(
            "tab {} is zoomed on its one pane, with nothing to hide; it is written not zoomed",
            tab.id
        );
    }
    shell_zoomed && shells > 1
}

impl MuxState {
    /// A picture of the tabs as they stand. `None` when there are no
    /// tabs: there is nothing to come back to.
    #[must_use]
    pub fn layout(&self) -> Option<Layout> {
        // A page is not part of what comes back at the next launch:
        // only tabs with shells are in the picture.
        //
        // A page is a whole tab and never one side of a split. Were
        // one found inside a tab's panes, that tab has no true
        // picture: it is left out, and said so, sooner than written
        // down wrong.
        let (shells, tabs): (Vec<usize>, Vec<TabLayout>) = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.page().is_none())
            .filter_map(|(index, tab)| Some((index, TabLayout::of(tab)?)))
            .unzip();
        if tabs.is_empty() {
            return None;
        }
        // The tab in front, counted among the tabs with shells; with a
        // page in front, the shell the page was opened from.
        let front = self.front_shell_tab();
        let current_tab = shells
            .iter()
            .position(|index| Some(*index) == front)
            .unwrap_or_else(|| {
                log::error!("the tab in front is not among the tabs with shells");
                0
            });
        let groups = groups::written(self, &shells);
        Some(Layout {
            version: if groups.is_some() {
                GROUPS_VERSION
            } else {
                LAYOUT_VERSION
            },
            current_tab,
            groups,
            tabs,
        })
    }
}
