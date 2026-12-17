//! Surfaces in the tab in front: opening one at the edge of the tab or
//! beside a leaf, giving a leaf of either kind the focus, and closing
//! one. The mux
//! holds no rule on how many surfaces a tab has or what they show: the
//! app asks for each.

use anyhow::{Context, Result, ensure};

use flux_terminal::PaneId;

use super::MuxState;
use crate::layout::RATIO_RANGE;
use crate::tab::Tab;
use crate::tree::{PaneNode, SplitAxis, Surface, put_beside, split_leaf};

impl MuxState {
    /// Open a surface at the right edge of the tab in front: the tab
    /// becomes a split side by side, all it held on the left, the new
    /// surface on the right with `share` of the room (held to
    /// [`RATIO_RANGE`]). For the changes column. Zoom ends, the
    /// surface has the focus, and the tab is laid out again. Returns
    /// the surface's id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front, it shows a page, or `share` is not
    /// a number between 0 and 1. Nothing changes then.
    pub fn open_surface_at_edge(&mut self, share: f32) -> Result<PaneId> {
        let ratio = ratio_leaving(share)?;
        let id = self.next_pane_id;
        let tab = self.shell_tab_in_front()?;
        let surface = PaneNode::Surface(Surface::new(id));
        put_beside(&mut tab.root, (SplitAxis::Horizontal, ratio), surface);
        tab.show_new_surface(id);
        self.next_pane_id += 1;
        Ok(id)
    }

    /// Open a surface right of leaf `target` of the tab in front: the
    /// leaf becomes a split side by side, `target` on the left, the
    /// new surface on the right with `share` of the leaf's room (held
    /// to [`RATIO_RANGE`]). For the file viewer; with the column open
    /// it lands left of the column, which is the root's right side.
    /// Zoom ends, the surface has the focus, and the tab is laid out
    /// again. Returns the surface's id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front, it shows a page, it holds no leaf
    /// `target`, or `share` is not a number between 0 and 1. Nothing
    /// changes then.
    pub fn open_surface_beside(&mut self, target: PaneId, share: f32) -> Result<PaneId> {
        let ratio = ratio_leaving(share)?;
        let id = self.next_pane_id;
        let tab = self.shell_tab_in_front()?;
        ensure!(
            tab.root.holds(target),
            "the tab in front holds no leaf {target}; no surface is opened beside it"
        );
        let surface = PaneNode::Surface(Surface::new(id));
        split_leaf(
            &mut tab.root,
            target,
            (SplitAxis::Horizontal, ratio),
            surface,
        )?;
        tab.show_new_surface(id);
        self.next_pane_id += 1;
        Ok(id)
    }

    /// Give leaf `id` of the tab in front, pane or surface, the focus.
    /// Zoom ends unless `id` is the zoomed leaf. False, with nothing
    /// changed, when the tab in front does not hold `id`, or there is
    /// no tab in front.
    pub fn focus_leaf(&mut self, id: PaneId) -> bool {
        let Some(tab) = self.tabs.get_mut(self.current_tab) else {
            return false;
        };
        if !tab.root.holds(id) {
            return false;
        }
        if tab.zoomed != Some(id) {
            tab.unzoom();
        }
        tab.note_shell_under();
        tab.focus = id;
        true
    }

    /// Close surface `id` of the tab in front: its sibling takes the
    /// split's room. With the focus, it hands the focus to the shell
    /// in front, the one under it. Zoom ends if it was the zoomed
    /// leaf, or if one leaf is left. The tab is laid out again. False,
    /// with nothing changed, when the tab in front holds no such
    /// surface, or there is no tab in front.
    pub fn close_surface(&mut self, id: PaneId) -> bool {
        self.tabs
            .get_mut(self.current_tab)
            .is_some_and(|tab| tab.close_surface(id))
    }

    /// The tab in front, when it holds shells: the only kind a surface
    /// opens in.
    fn shell_tab_in_front(&mut self) -> Result<&mut Tab> {
        let tab = self
            .tabs
            .get_mut(self.current_tab)
            .context("no tab is open to put a surface in")?;
        ensure!(
            tab.page().is_none(),
            "the tab in front shows a page; a surface opens only among shells"
        );
        Ok(tab)
    }
}

/// The ratio that leaves a new surface `share` of a split's room, held
/// to [`RATIO_RANGE`].
///
/// # Errors
///
/// If `share` is not a number between 0 and 1, both left out.
fn ratio_leaving(share: f32) -> Result<f32> {
    ensure!(
        share > 0.0 && share < 1.0,
        "a surface's share of the room is {share}; it must be a number between 0 and 1"
    );
    // `max` then `min`, not `clamp`: as in the divider's moves.
    Ok((1.0 - share)
        .max(*RATIO_RANGE.start())
        .min(*RATIO_RANGE.end()))
}
