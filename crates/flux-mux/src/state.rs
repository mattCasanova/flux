//! The whole mux: every tab, which one is in front, and the domains
//! panes start in. Opening, closing and choosing tabs, splitting and
//! closing panes, and flagging background tabs.

use anyhow::{Context, Result};

use flux_terminal::{Domain, PaneId};
use flux_types::Rect;
use flux_types::num;

use crate::pane::{NewPane, Pane};
use crate::tab::{Attention, Page, Tab};
use crate::tree::{PaneNode, SplitAxis, split_at};

/// All tabs, the focus, and the domains panes can spawn in.
pub struct MuxState {
    /// Every tab, in sidebar order.
    pub tabs: Vec<Tab>,
    /// Index into `tabs` of the tab on screen.
    pub current_tab: usize,
    /// The shell tab that was in front when a page was opened: where
    /// leaving the page goes back to. A tab's id, so it holds while
    /// other tabs come and go.
    behind_page: Option<u64>,
    domains: Vec<Box<dyn Domain>>,
    pub(crate) next_pane_id: PaneId,
    pub(crate) next_tab_id: u64,
}

impl Default for MuxState {
    fn default() -> Self {
        Self::new()
    }
}

impl MuxState {
    /// A mux with no tabs and no domains.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            current_tab: 0,
            behind_page: None,
            domains: Vec::new(),
            next_pane_id: 0,
            next_tab_id: 0,
        }
    }

    /// Register a domain (its id comes from the domain itself).
    pub fn add_domain(&mut self, domain: Box<dyn Domain>) {
        self.domains.push(domain);
    }

    pub(crate) fn spawn_pane(&mut self, new: NewPane) -> Result<Pane> {
        let NewPane {
            domain_id,
            spec,
            cols,
            rows,
            wake,
            terminal,
            input,
        } = new;
        let domain = self
            .domains
            .iter()
            .find(|d| d.id() == domain_id)
            .with_context(|| format!("no domain with id {domain_id}"))?;
        let pty = domain.spawn_pane(&spec, cols, rows, wake)?;
        let pane = Pane {
            id: self.next_pane_id,
            domain_id,
            pty,
            terminal,
            input,
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
            chrome: (false, 1),
            last_output: None,
            last_input: None,
            last_byte: None,
            title: None,
            command_title: None,
            said: None,
            said_by: None,
            start_dir: spec.cwd,
        };
        self.next_pane_id += 1;
        Ok(pane)
    }

    /// Start `new` and wrap it in a new tab, which takes focus.
    ///
    /// # Errors
    ///
    /// If `new` names a domain this mux does not have, or that domain
    /// cannot start the pane. No tab is added then.
    pub fn create_tab(&mut self, new: NewPane) -> Result<&mut Tab> {
        let pane = self.spawn_pane(new)?;
        let tab = Tab {
            id: self.next_tab_id,
            focus: pane.id,
            root: PaneNode::Leaf(Box::new(pane)),
            attention: None,
            zoomed: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
        };
        self.next_tab_id += 1;
        self.tabs.push(tab);
        self.current_tab = self.tabs.len() - 1;
        self.tabs
            .last_mut()
            .context("the tab just added is not there")
    }

    /// Show `page`: go to the tab that already shows it, or open one
    /// at the end. Either way that tab is the one in front.
    pub fn open_page(&mut self, page: Page) {
        // Remember the shell this was opened from. Opening the page
        // again while on a page keeps the first answer.
        if let Some(tab) = self.focused_tab().filter(|tab| tab.page().is_none()) {
            self.behind_page = Some(tab.id);
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.page() == Some(page)) {
            self.current_tab = index;
            self.mark_current_seen();
            return;
        }
        self.tabs.push(Tab {
            id: self.next_tab_id,
            // A page has no pane to focus; this id is never a pane's.
            focus: PaneId::MAX,
            root: PaneNode::Page(page),
            attention: None,
            zoomed: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
        });
        self.next_tab_id += 1;
        self.current_tab = self.tabs.len() - 1;
    }

    /// The shell tab to fall back on when a page is in front: the one
    /// the page was opened from if it is still there, else the shell
    /// tab before the one in front, else the first there is. `None`
    /// when no tab holds a shell.
    #[must_use]
    pub fn shell_behind(&self) -> Option<usize> {
        let shell = |tab: &Tab| tab.page().is_none();
        let remembered = self
            .behind_page
            .and_then(|id| self.tabs.iter().position(|tab| tab.id == id && shell(tab)));
        let before = self.tabs.iter().take(self.current_tab).rposition(shell);
        remembered
            .or(before)
            .or_else(|| self.tabs.iter().position(shell))
    }

    /// The shell tab in front, or the one to fall back on while a
    /// page is: the tab whose folder a new tab opens in, and the one
    /// a saved layout calls current.
    #[must_use]
    pub fn front_shell_tab(&self) -> Option<usize> {
        match self.focused_tab() {
            Some(tab) if tab.page().is_none() => Some(self.current_tab),
            _ => self.shell_behind(),
        }
    }

    /// True when no tab holds a shell any more: nothing, or pages
    /// only. The window's work is done.
    #[must_use]
    pub fn no_shells_left(&self) -> bool {
        self.tabs.iter().all(|tab| tab.page().is_some())
    }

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

    /// The focused pane of the tab on screen, if there is one.
    #[must_use]
    pub fn focused_pane(&self) -> Option<&Pane> {
        self.tabs
            .get(self.current_tab)
            .and_then(|tab| tab.focused_pane())
    }

    /// The focused pane of the tab on screen, mutable.
    pub fn focused_pane_mut(&mut self) -> Option<&mut Pane> {
        self.tabs
            .get_mut(self.current_tab)
            .and_then(|tab| tab.focused_pane_mut())
    }

    /// The tab on screen. None only when there are no tabs.
    #[must_use]
    pub fn focused_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current_tab)
    }

    /// The tab on screen, mutable.
    pub fn focused_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.current_tab)
    }

    /// Every pane in every tab, mutable — for draining PTYs.
    pub fn all_panes_mut(&mut self) -> Vec<(usize, &mut Pane)> {
        let mut out = Vec::new();
        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            for pane in tab.root.panes_mut() {
                out.push((idx, pane));
            }
        }
        out
    }

    /// Focus tab `index` (0-based). Out of range is a no-op. Returns
    /// true if the focus changed.
    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() && index != self.current_tab {
            self.current_tab = index;
            self.mark_current_seen();
            true
        } else {
            false
        }
    }

    /// Focus the next/previous tab, wrapping. `step` is +1 or -1.
    pub fn cycle_tab(&mut self, step: i32) -> bool {
        let n = self.tabs.len();
        if n < 2 {
            return false;
        }
        // Round the ring of tabs, either way.
        let (at, count) = (
            num::i64_from_usize(self.current_tab),
            num::i64_from_usize(n),
        );
        self.current_tab = num::usize_from_i64((at + i64::from(step)).rem_euclid(count));
        self.mark_current_seen();
        true
    }

    /// Remove tab `index`. Focus moves to the tab that took its slot
    /// (or the new last tab). Returns true when no shell remains in
    /// any tab (see [`Self::no_shells_left`]).
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            let closed = self.tabs.remove(index);
            let was_in_front = index == self.current_tab;
            match index.cmp(&self.current_tab) {
                std::cmp::Ordering::Less => self.current_tab -= 1,
                _ => {
                    self.current_tab = self.current_tab.min(self.tabs.len().saturating_sub(1));
                }
            }
            // A page closing goes back to the shell it was opened
            // from. A shell tab closing must not bring a page to the
            // front uninvited: the next tab in front is a shell, if
            // one is left.
            if was_in_front {
                let landed_on_page = self
                    .tabs
                    .get(self.current_tab)
                    .is_some_and(|tab| tab.page().is_some());
                let shell = if closed.page().is_some() {
                    self.shell_behind()
                } else if landed_on_page {
                    self.shell_before_current()
                } else {
                    None
                };
                if let Some(shell) = shell {
                    self.current_tab = shell;
                }
            }
            // Closing a tab can put a different one on screen.
            self.mark_current_seen();
        }
        self.no_shells_left()
    }

    /// The shell tab before the one in front, else the first there
    /// is.
    fn shell_before_current(&self) -> Option<usize> {
        let shell = |tab: &Tab| tab.page().is_none();
        self.tabs
            .iter()
            .take(self.current_tab)
            .rposition(shell)
            .or_else(|| self.tabs.iter().position(shell))
    }

    /// The tab on screen has been seen: whatever it was flagging is
    /// no longer news.
    fn mark_current_seen(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.current_tab) {
            tab.attention = None;
        }
    }

    /// Notice commands that finished since the last call. Run after
    /// PTY output has been processed. A command finishing in a
    /// background tab flags that tab ([`Attention::Finished`] or
    /// [`Attention::Failed`]); in the tab on screen it flags nothing —
    /// you watched it happen.
    pub fn track_activity(&mut self) {
        let current = self.current_tab;
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            let mut noted: Option<Attention> = None;
            for pane in tab.root.panes_mut() {
                // Drained for every tab, the one on screen included,
                // so nothing old is reported after a tab switch.
                // A program that reports finishing its work (an agent
                // done with a turn) is noted like a command that did.
                pane.drop_status_of_a_program_that_left();
                let says = pane.terminal.program_status().map(|said| said.state);
                if says != pane.said {
                    use flux_terminal::status::State;
                    let was_busy = matches!(pane.said, Some(State::Working | State::Blocked));
                    noted = noted.max(match says {
                        Some(State::Done) if was_busy => Some(Attention::Finished),
                        Some(State::Error) if was_busy => Some(Attention::Failed),
                        _ => None,
                    });
                    pane.said = says;
                }
                for code in pane.terminal.take_finished_commands() {
                    let failed = code.is_some_and(|code| code != 0);
                    noted = noted.max(Some(if failed {
                        Attention::Failed
                    } else {
                        Attention::Finished
                    }));
                }
            }
            if index != current
                && let Some(event) = noted
            {
                tab.note(event);
            }
        }
    }

    /// A program in tab `index` rang the bell. Flags the tab unless it
    /// is the one on screen.
    pub fn note_bell(&mut self, index: usize) {
        if index != self.current_tab
            && let Some(tab) = self.tabs.get_mut(index)
        {
            tab.note(Attention::Bell);
        }
    }
}

impl std::fmt::Debug for MuxState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MuxState").finish_non_exhaustive()
    }
}
