//! One tab: a pane tree or a page, which leaf has focus, the shell in
//! front while a surface has it, zoom, and the flag a background tab
//! raises.

use flux_terminal::PaneId;
use flux_types::Rect;
use flux_types::num;

use crate::pane::Pane;
use crate::tree::{Leaf, PaneNode, Surface};

/// A workspace: a pane tree plus which leaf, pane or surface, has
/// focus.
#[derive(Debug)]
pub struct Tab {
    /// Stable identity: a tab keeps it when others close or move.
    pub id: u64,
    /// A name the person gave it. `None`: it is called by what runs
    /// in it. Held on the tab, not a pane, so it stays as the focus
    /// moves between the tab's panes. Set through
    /// [`crate::MuxState::name_tab`], read through [`Tab::name`].
    pub(crate) name: Option<String>,
    /// The tab's pane tree, or the page it shows.
    pub root: PaneNode,
    /// Id of the leaf with focus: a pane, or a surface.
    ///
    /// Write only a shell's id here. A surface takes the focus through
    /// [`crate::MuxState::focus_leaf`], which first notes the shell
    /// under it; a surface's id written here skips that, and
    /// [`Tab::shell_in_front`] would name a stale shell. A shell's id
    /// written here is sound: with a shell in focus the shell in front
    /// is that shell, and `shell_under` is not read until a surface
    /// takes the focus again, by a way that notes it first.
    pub focus: PaneId,
    /// The shell a surface with the focus stands over: the one
    /// [`Tab::shell_in_front`] names then. Written in two places and
    /// no more: by [`Tab::note_shell_under`] before a surface takes
    /// the focus, and by [`Tab::hand_on`] when the shell it names
    /// goes. Read only while a surface has the focus.
    pub(crate) shell_under: Option<PaneId>,
    /// Something happened here while the tab was in the background.
    /// Cleared when the tab is shown.
    pub attention: Option<Attention>,
    /// The leaf, pane or surface, shown alone over the whole tab, the
    /// others hidden but alive. Only ever the focused leaf: anything
    /// that moves focus or reshapes the tree clears it. Read through
    /// [`Tab::is_zoomed`], never directly.
    pub(crate) zoomed: Option<PaneId>,
    /// The rect the tree was last laid out over, so leaving zoom can
    /// restore every pane's place without the window's help.
    pub(crate) content: Rect,
    /// The gap between split panes at that layout, in pixels: it
    /// goes with the screen's scale, which only the caller knows.
    pub(crate) gutter: f32,
}

/// What happened in a background tab, most important last: a later,
/// lesser event never hides an earlier, greater one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attention {
    /// A command finished successfully (or with an unknown exit code).
    Finished,
    /// A program rang the bell — it wants you.
    Bell,
    /// A command finished with a non-zero exit code.
    Failed,
}

impl Tab {
    /// The page this tab shows, if it shows one and not panes.
    #[must_use]
    pub const fn page(&self) -> Option<Page> {
        match self.root {
            PaneNode::Page(page) => Some(page),
            PaneNode::Leaf(_) | PaneNode::Surface(_) | PaneNode::Split { .. } => None,
        }
    }

    /// The title the program of the shell in front set, if any (see
    /// [`Self::shell_in_front`]).
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.shell_in_front()?.title.as_deref()
    }

    /// The name the person gave this tab, if any; `None` when it is
    /// called by what runs in it. Public for the app, which shows the
    /// tab by its name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Record `event`, keeping whichever is more important.
    pub(crate) fn note(&mut self, event: Attention) {
        self.attention = self.attention.max(Some(event));
    }

    /// The pane with focus. None on a page tab, which has no panes,
    /// and while a surface has the focus.
    #[must_use]
    pub fn focused_pane(&self) -> Option<&Pane> {
        self.root.find(self.focus)
    }

    /// The leaf with focus, pane or surface. None on a page tab.
    #[must_use]
    pub fn focused_leaf(&self) -> Option<Leaf<'_>> {
        self.root.leaf(self.focus)
    }

    /// The shell the tab's work goes to: the focused pane; while a
    /// surface has the focus, the shell that had it before (or, had
    /// that one gone, its heir). The tab's title and folder are this
    /// shell's. None on a page tab, and while the focus names no leaf
    /// of the tab, as for [`Self::focused_pane`].
    ///
    /// With a surface in focus and no shell under it that the tab
    /// holds, the first shell stands in, and the error is logged:
    /// every way a surface takes the focus notes the shell under it.
    /// A tab of surfaces with no shell at all has none in front, and
    /// says so.
    #[must_use]
    pub fn shell_in_front(&self) -> Option<&Pane> {
        let surface = match self.focused_leaf()? {
            Leaf::Shell(pane) => return Some(pane),
            Leaf::Surface(surface) => surface.id,
        };
        self.shell_under
            .and_then(|id| self.root.find(id))
            .or_else(|| self.stand_in(surface))
    }

    /// The shell in front when surface `surface` has the focus and the
    /// shell under it is not in the tab: the first shell, if any. A
    /// bug either way, logged.
    fn stand_in(&self, surface: PaneId) -> Option<&Pane> {
        let first = self.root.panes().into_iter().next();
        match first {
            Some(_) => log::error!(
                "surface {surface} has the focus, and the shell under it, {:?}, is not in its tab; the first shell stands in",
                self.shell_under
            ),
            None => log::error!(
                "surface {surface} has the focus, and its tab holds no shell; no shell is in front"
            ),
        }
        first
    }

    /// Every surface in the tab, in layout order.
    #[must_use]
    pub fn surfaces(&self) -> Vec<&Surface> {
        let surface = |leaf| match leaf {
            Leaf::Surface(surface) => Some(surface),
            Leaf::Shell(_) => None,
        };
        self.root.leaves().into_iter().filter_map(surface).collect()
    }

    /// Before the focus moves: a shell with the focus now becomes the
    /// shell under the surfaces, the one [`Self::shell_in_front`]
    /// names while a surface has the focus. With a surface (or
    /// nothing) in focus it is left as it is. Every path that gives a
    /// surface the focus calls this first.
    pub(crate) fn note_shell_under(&mut self) {
        if self.root.contains(self.focus) {
            self.shell_under = Some(self.focus);
        }
    }

    /// Shell `leaving` has gone: `heir`, the next shell in layout
    /// order (else the one before), takes the focus if `leaving` had
    /// it, and its place under the surfaces if it held that. The
    /// second writer of `shell_under`. A surface never takes the focus
    /// by a shell's going.
    pub(crate) fn hand_on(&mut self, leaving: PaneId, heir: PaneId) {
        if self.focus == leaving {
            self.focus = heir;
        }
        if self.shell_under == Some(leaving) {
            self.shell_under = Some(heir);
        }
    }

    /// Close surface `id`: its sibling takes the split's room. With
    /// the focus, it hands the focus to the shell in front as it was,
    /// the shell under it. Zoom ends if the surface was zoomed, or if
    /// one leaf is left. The tab is laid out again. False, with
    /// nothing changed, if the tab holds no such surface.
    pub(crate) fn close_surface(&mut self, id: PaneId) -> bool {
        if !matches!(self.root.leaf(id), Some(Leaf::Surface(_))) {
            return false;
        }
        let focused = self.focus == id;
        let front = focused
            .then(|| self.shell_in_front().map(|pane| pane.id))
            .flatten();
        if self.root.remove_surface(id).is_none() {
            log::error!("surface {id} is in its tab but could not be removed; it stays open");
            return false;
        }
        if self.zoomed == Some(id) || self.root.leaves().len() < 2 {
            self.zoomed = None;
        }
        if focused {
            match front {
                Some(shell) => self.focus = shell,
                None => log::error!(
                    "surface {id} had the focus, and its tab has no shell to take it; the tab has no focus"
                ),
            }
        }
        self.lay_out();
        true
    }

    /// Surface `id`, just put in the tree, comes into view with the
    /// focus: zoom ends (what is new must be seen), the shell that
    /// had the focus is noted under it, and the tab is laid out again.
    pub(crate) fn show_new_surface(&mut self, id: PaneId) {
        self.zoomed = None;
        self.note_shell_under();
        self.focus = id;
        self.lay_out();
    }

    /// The pane with focus, mutable. None on a page tab.
    pub fn focused_pane_mut(&mut self) -> Option<&mut Pane> {
        self.root.find_mut(self.focus)
    }

    /// True while the focused leaf, pane or surface, is shown alone.
    #[must_use]
    pub fn is_zoomed(&self) -> bool {
        self.zoom_target().is_some()
    }

    /// The zoomed leaf's id, checked against the tree. A zoomed id
    /// that is not in the tab is a bug (every path that removes a
    /// leaf ends zoom first): say so and treat the tab as not zoomed,
    /// so no caller is left with an empty list of leaves.
    fn zoom_target(&self) -> Option<PaneId> {
        let id = self.zoomed?;
        if self.root.holds(id) {
            Some(id)
        } else {
            log::error!("zoomed pane {id} is not in its tab; treating the tab as not zoomed");
            None
        }
    }

    /// Show the focused leaf, pane or surface, alone, or bring the
    /// others back. Returns false (and does nothing) in a tab of one
    /// leaf: there is nothing to hide.
    pub fn toggle_zoom(&mut self) -> bool {
        if self.is_zoomed() {
            self.unzoom();
            return true;
        }
        if matches!(
            self.root,
            PaneNode::Leaf(_) | PaneNode::Surface(_) | PaneNode::Page(_)
        ) {
            return false;
        }
        self.zoomed = Some(self.focus);
        self.lay_out();
        true
    }

    /// Leave zoom, if zoomed, and put every leaf back in its place.
    pub fn unzoom(&mut self) {
        if self.zoomed.take().is_some() {
            self.lay_out();
        }
    }

    /// Give every visible leaf its viewport inside `content`. Zoomed,
    /// the focused leaf gets all of it and hidden panes keep the size
    /// they had, so their programs are not told to redraw for a
    /// screen nobody sees. `scale` is how many pixels a point is on
    /// the screen the tab is on: the gap between split panes is
    /// [`crate::split_gutter`] of it.
    pub fn layout(&mut self, content: Rect, scale: f32) {
        self.content = content;
        self.gutter = crate::split_gutter(scale);
        self.lay_out();
    }

    /// Place the leaves again in the room, and with the gap, of the
    /// last [`Self::layout`].
    pub(crate) fn lay_out(&mut self) {
        let (content, gutter) = (self.content, self.gutter);
        self.zoomed = self.zoom_target();
        let alone = self.zoomed.is_some_and(|id| self.root.place(id, content));
        if !alone {
            self.root.layout(content, gutter);
        }
    }

    /// The room the tab's panes share, as last laid out.
    #[must_use]
    pub const fn content(&self) -> Rect {
        self.content
    }

    /// Divider lines between the visible leaves: none while zoomed.
    #[must_use]
    pub fn dividers(&self) -> Vec<Rect> {
        let mut out = Vec::new();
        if !self.is_zoomed() {
            self.root.dividers(self.content, self.gutter, &mut out);
        }
        out
    }

    /// The panes on screen: all of them, the zoomed one alone, or
    /// none while a surface is zoomed.
    #[must_use]
    pub fn visible_panes(&self) -> Vec<&Pane> {
        match self.zoom_target() {
            Some(id) => self.root.find(id).into_iter().collect(),
            None => self.root.panes(),
        }
    }

    /// The panes on screen, mutable: all of them, the zoomed one
    /// alone, or none while a surface is zoomed.
    pub fn visible_panes_mut(&mut self) -> Vec<&mut Pane> {
        match self.zoom_target() {
            Some(id) => self.root.find_mut(id).into_iter().collect(),
            None => self.root.panes_mut(),
        }
    }

    /// The leaves on screen, panes and surfaces, for drawing: all of
    /// them, or the zoomed one alone.
    #[must_use]
    pub fn visible_leaves(&self) -> Vec<Leaf<'_>> {
        match self.zoom_target() {
            Some(id) => self.root.leaf(id).into_iter().collect(),
            None => self.root.leaves(),
        }
    }

    /// How many panes (shells) zoom is hiding: zoomed on a pane, the
    /// other panes; on a surface, every pane.
    #[must_use]
    pub fn hidden_panes(&self) -> usize {
        // The panes on screen are some of the tab's panes.
        self.root.panes().len() - self.visible_panes().len()
    }

    /// How many leaves, panes and surfaces, zoom is hiding: every leaf
    /// but the zoomed one.
    #[must_use]
    pub fn hidden_leaves(&self) -> usize {
        // The leaves on screen are some of the tab's leaves.
        self.root.leaves().len() - self.visible_leaves().len()
    }

    /// Move focus to the leaf, pane or surface, whose viewport is
    /// nearest in `direction` from the focused leaf's center. Of two
    /// as near, the first in layout order. Returns true if focus moved.
    ///
    /// Leaves zoom first: the neighbors come back and focus moves
    /// among them, as it would have before zooming.
    pub fn focus_direction(&mut self, dx: i32, dy: i32) -> bool {
        self.unzoom();
        let Some(cur) = self.focused_leaf() else {
            return false;
        };
        let (cx, cy) = center(cur.viewport());
        let mut best: Option<(f32, PaneId)> = None;
        for leaf in self.root.leaves() {
            if leaf.id() == self.focus {
                continue;
            }
            let (px, py) = center(leaf.viewport());
            let (ox, oy) = (px - cx, py - cy);
            // Must lie in the requested direction.
            let along = ox * num::f32_from_i32(dx) + oy * num::f32_from_i32(dy);
            if along <= 0.0 {
                continue;
            }
            let across = if dx != 0 { oy.abs() } else { ox.abs() };
            let score = along + across * 2.0;
            // Strictly less: a tie stays with the first in layout order.
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, leaf.id()));
            }
        }
        if let Some((_, id)) = best {
            self.note_shell_under();
            self.focus = id;
            true
        } else {
            false
        }
    }
}

const fn center(r: Rect) -> (f32, f32) {
    (r.x + r.width * 0.5, r.y + r.height * 0.5)
}

/// A page a tab can show in place of panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// The settings page.
    Settings,
}
