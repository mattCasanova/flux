//! Splitting and closing panes in the tab in front, and dropping a
//! pane whose shell exited. A tab whose last shell closes or exits is
//! empty, whatever surfaces it holds: that shell is not taken out of
//! the tree, and the caller closes the tab.

use anyhow::{Context, Result};

use flux_terminal::PaneId;

use super::MuxState;
use crate::pane::NewPane;
use crate::tree::{Leaf, SplitAxis, split_at};

impl MuxState {
    /// Split the focused pane of the current tab along `axis`; the new
    /// shell goes right/below and takes focus. Returns the new pane id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front or it shows a page, so there is no
    /// pane to split; if a surface has the focus (it has no shell to
    /// split: a state that happens, logged at debug); if the tab's
    /// focus is not one of its leaves (a bug elsewhere, logged here);
    /// or if the new pane does not start (see [`Self::create_tab`]).
    /// The tab is left as it was: its zoom stands, and where the split
    /// is refused no shell is started.
    pub fn split_focused(&mut self, axis: SplitAxis, new: NewPane) -> Result<PaneId> {
        anyhow::ensure!(
            self.focused_tab().is_some_and(|tab| tab.page().is_none()),
            "the tab in front has no pane to split"
        );
        let tab = self.focused_tab().context("no focused pane to split")?;
        let target = tab.focus;
        // Asked before a shell is started or the zoom ended: a split
        // that cannot be made must cost nothing.
        if !tab.root.contains(target) {
            if tab.root.holds(target) {
                log::debug!(
                    "surface {target} has the focus and no shell to split; nothing is split and no shell is started"
                );
                anyhow::bail!("the focus is on a surface, which has no shell to split");
            }
            log::error!(
                "the tab in front focuses pane {target}, which it does not hold; nothing is split and no shell is started"
            );
            anyhow::bail!("the focused pane {target} is not in its tab");
        }
        self.split_pane(target, axis, new)
    }

    /// Split shell `target` of the tab in front along `axis`, wherever
    /// the focus is: the new shell goes right/below and takes the
    /// focus, and zoom ends. Returns the new pane's id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front or it shows a page; if `target` is
    /// not a shell of that tab (a surface's id is not); or if the new
    /// pane does not start (see [`Self::create_tab`]). Nothing changes
    /// then: the tree, the focus and the zoom are as they were, and
    /// where the split is refused no shell is started.
    pub fn split_pane(&mut self, target: PaneId, axis: SplitAxis, new: NewPane) -> Result<PaneId> {
        let tab = self.focused_tab().context("no tab is open to split in")?;
        // A page's tab holds no shell, so this refuses it too.
        anyhow::ensure!(
            tab.root.contains(target),
            "pane {target} is not a shell of the tab in front; nothing is split"
        );
        let pane = self.spawn_pane(new)?;
        let new_id = pane.id;
        let tab = self.tabs.get_mut(self.current_tab).context("no tab")?;
        // The new pane must be seen, so a split ends zoom.
        tab.unzoom();
        split_at(&mut tab.root, target, axis, pane)?;
        tab.focus = new_id;
        Ok(new_id)
    }

    /// Close the focused leaf of the current tab. A surface is closed
    /// and the tab keeps its shells: false. For a pane, true when the
    /// tab is now empty: it was the tab's last shell, which stays in
    /// the tree for the caller to close the tab, surfaces and all.
    pub fn close_focused_pane(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.current_tab) else {
            return false;
        };
        let focus = tab.focus;
        if matches!(tab.focused_leaf(), Some(Leaf::Surface(_))) {
            tab.close_surface(focus);
            return false;
        }
        // Asked first, by counting shells: the last one is not taken
        // out, and has no neighbor to look for.
        if tab.root.panes().len() < 2 {
            if tab.page().is_none() && tab.focused_leaf().is_none() {
                log::error!(
                    "tab {} focuses {focus}, which is none of its leaves; with one shell left, the tab is reported empty",
                    tab.id
                );
            }
            return true;
        }
        let Some(neighbor) = tab.root.neighbor_of(focus) else {
            // The focus names a pane the tab does not hold (logged
            // above): there is nothing to close. Put the focus back
            // on a pane that is there.
            if let Some(first) = tab.root.ids().first() {
                tab.focus = *first;
            }
            return false;
        };
        // The zoomed leaf is the focused one, and it is going away.
        tab.unzoom();
        if tab.root.remove_leaf(focus).is_none() {
            log::error!("pane {focus} is in its tab but could not be removed; it stays open");
            return false;
        }
        tab.hand_on(focus, neighbor);
        false
    }

    /// Remove the pane with `pane_id` from whichever tab holds it (its
    /// shell exited). Returns `Some(tab_index)` when it was that tab's
    /// last shell: the tab is empty, whatever surfaces it holds, and
    /// the caller closes it; the shell is not taken out of the tree.
    /// `None` otherwise, the pane gone and its heir holding what it
    /// held: the focus, the place under the surfaces.
    pub fn remove_pane_anywhere(&mut self, pane_id: PaneId) -> Option<usize> {
        let (tab_idx, tab) = self
            .tabs
            .iter_mut()
            .enumerate()
            .find(|(_, t)| t.root.contains(pane_id))?;
        // Asked first, by counting shells: the last one is not taken
        // out, and has no neighbor to look for.
        if tab.root.panes().len() < 2 {
            return Some(tab_idx);
        }
        // Two shells or more, this one among them: there is a
        // neighbor, and were there none it is logged where looked for.
        let heir = tab.root.neighbor_of(pane_id)?;
        // A hidden pane's shell exiting leaves zoom alone; the zoomed
        // pane's own exit ends it.
        if tab.zoomed == Some(pane_id) {
            tab.unzoom();
        }
        if tab.root.remove_leaf(pane_id).is_none() {
            log::error!("pane {pane_id} is in a tab but could not be removed; it stays open");
            return None;
        }
        if tab.root.leaves().len() < 2 {
            // The last hidden leaf is gone: nothing left to zoom over.
            tab.unzoom();
        }
        tab.hand_on(pane_id, heir);
        None
    }
}
