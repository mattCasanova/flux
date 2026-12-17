//! Splitting and closing panes in the tab in front, and dropping a
//! pane whose shell exited.

use anyhow::{Context, Result};

use flux_terminal::PaneId;

use super::MuxState;
use crate::pane::NewPane;
use crate::tree::{PaneNode, SplitAxis, split_at};

impl MuxState {
    /// Split the focused pane of the current tab along `axis`; the new
    /// shell goes right/below and takes focus. Returns the new pane id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front or it shows a page, so there is no
    /// pane to split; if the tab's focus is not one of its panes (a
    /// bug elsewhere, logged here); or if the new pane does not start
    /// (see [`Self::create_tab`]). The tab is left as it was: its
    /// zoom stands, and where the split is refused no shell is
    /// started.
    pub fn split_focused(&mut self, axis: SplitAxis, new: NewPane) -> Result<PaneId> {
        anyhow::ensure!(
            self.focused_tab().is_some_and(|tab| tab.page().is_none()),
            "the tab in front has no pane to split"
        );
        let target = self
            .focused_tab()
            .map(|t| t.focus)
            .context("no focused pane to split")?;
        // Asked before a shell is started or the zoom ended: a split
        // that cannot be made must cost nothing.
        if !self
            .focused_tab()
            .is_some_and(|tab| tab.root.contains(target))
        {
            log::error!(
                "the tab in front focuses pane {target}, which it does not hold; nothing is split and no shell is started"
            );
            anyhow::bail!("the focused pane {target} is not in its tab");
        }
        let pane = self.spawn_pane(new)?;
        let new_id = pane.id;
        let tab = self.tabs.get_mut(self.current_tab).context("no tab")?;
        // The new pane must be seen, so a split ends zoom.
        tab.unzoom();
        split_at(&mut tab.root, target, axis, pane)?;
        tab.focus = new_id;
        Ok(new_id)
    }

    /// Close the focused pane of the current tab. Returns true when the
    /// tab is now empty (caller closes the tab instead).
    pub fn close_focused_pane(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.current_tab) else {
            return false;
        };
        let focus = tab.focus;
        if matches!(tab.root, PaneNode::Leaf(_) | PaneNode::Page(_)) {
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
        // The zoomed pane is the focused one, and it is going away.
        tab.unzoom();
        if tab.root.remove_leaf(focus).is_none() {
            log::error!("pane {focus} is in its tab but could not be removed; it stays open");
            return false;
        }
        tab.focus = neighbor;
        false
    }

    /// Remove the pane with `pane_id` from whichever tab holds it (its
    /// shell exited). Returns `Some(tab_index)` when that removal
    /// emptied the tab (caller closes it), `None` otherwise.
    pub fn remove_pane_anywhere(&mut self, pane_id: PaneId) -> Option<usize> {
        let (tab_idx, tab) = self
            .tabs
            .iter_mut()
            .enumerate()
            .find(|(_, t)| t.root.contains(pane_id))?;
        if matches!(&tab.root, PaneNode::Leaf(p) if p.id == pane_id) {
            return Some(tab_idx);
        }
        let neighbor = tab.root.neighbor_of(pane_id);
        // A hidden pane's shell exiting leaves zoom alone; the zoomed
        // pane's own exit ends it.
        if tab.zoomed == Some(pane_id) {
            tab.unzoom();
        }
        if tab.root.remove_leaf(pane_id).is_none() {
            log::error!("pane {pane_id} is in a tab but could not be removed; it stays open");
            return None;
        }
        if matches!(tab.root, PaneNode::Leaf(_)) {
            // The last hidden pane is gone: nothing left to zoom over.
            tab.unzoom();
        }
        if tab.focus == pane_id {
            // Without a neighbor (logged where it was looked for) the
            // first pane left stands in: one that exists.
            match neighbor.or_else(|| tab.root.ids().first().copied()) {
                Some(next) => tab.focus = next,
                None => log::error!(
                    "pane {pane_id} had the focus and left no pane to take it; the tab has no focus"
                ),
            }
        }
        None
    }
}
