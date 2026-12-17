//! The whole mux: every tab, which one is in front, the groups the
//! shells are in, and the domains panes start in. Opening, closing
//! and choosing tabs, splitting and closing panes, and flagging
//! background tabs.

use anyhow::{Context, Result, ensure};

use flux_terminal::{Domain, PaneId};
use flux_types::Rect;
use flux_types::num;

use crate::pane::{NewPane, Pane};
use crate::tab::{Attention, Page, Tab};
use crate::tree::PaneNode;

pub(crate) use group::Group;
pub use group::GroupView;

mod group;
mod panes;
mod surfaces;

/// Most shells the mux holds at once. A saved layout is held to the
/// same number: each of its panes starts a process when it is read.
pub(crate) const MAX_TABS: usize = 64;

/// A new tab or group refused: 64 shells are open.
///
/// No shell was started. [`MuxState::create_tab`] and
/// [`MuxState::create_group`] return it inside their error exactly
/// then, so a caller tells it from a shell that would not start by
/// type, `error.is::<TabsFull>()`, not by the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabsFull;

impl std::fmt::Display for TabsFull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{MAX_TABS} tabs are open, the most there may be")
    }
}

impl std::error::Error for TabsFull {}

/// Most groups the mux holds at once: one for each digit key. A saved
/// layout is held to the same number.
pub(crate) const MAX_GROUPS: usize = 9;

/// A new group refused: nine groups are open.
///
/// No shell was started. [`MuxState::create_group`] returns it inside
/// its error exactly then, so a caller tells it from a shell that
/// would not start by type, `error.is::<GroupsFull>()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupsFull;

impl std::fmt::Display for GroupsFull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{MAX_GROUPS} groups are open, the most there may be")
    }
}

impl std::error::Error for GroupsFull {}

/// All tabs, the focus, and the domains panes can spawn in.
pub struct MuxState {
    /// Every tab, in sidebar order.
    pub tabs: Vec<Tab>,
    /// Index into `tabs` of the tab on screen.
    pub current_tab: usize,
    /// The shell tab that was in front when the page in front was
    /// reached: where leaving the page goes back to. A tab's id, so it
    /// holds while other tabs come and go. Set only while a page is in
    /// front; a shell coming in front clears it.
    behind_page: Option<u64>,
    /// The groups the shells are in, in the order of the flat list:
    /// the shells of group 0, then of group 1, and so on, then the
    /// pages. Empty exactly when no shell is left.
    groups: Vec<Group>,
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
            groups: Vec::new(),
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
        let plain = !domain.shell_marks_prompts();
        let mut pane = Pane::new(self.next_pane_id, domain_id, pty, terminal, input);
        pane.start_dir = spec.cwd;
        pane.plain = plain;
        self.next_pane_id += 1;
        Ok(pane)
    }

    /// A new tab around a shell started from `new`, not yet in the
    /// list. Refused, with no shell started, when [`MAX_TABS`] shells
    /// are open.
    fn shell_tab(&mut self, new: NewPane) -> Result<Tab> {
        let shells = self.tabs.iter().filter(|tab| tab.page().is_none()).count();
        ensure!(shells < MAX_TABS, TabsFull);
        let pane = self.spawn_pane(new)?;
        let tab = Tab {
            id: self.next_tab_id,
            name: None,
            focus: pane.id,
            root: PaneNode::Leaf(Box::new(pane)),
            attention: None,
            zoomed: None,
            shell_under: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
            gutter: crate::split_gutter(1.0),
        };
        self.next_tab_id += 1;
        Ok(tab)
    }

    /// Start `new` in a new tab at the end of the open group, and put
    /// it on screen. With no shell left the tab makes group 0, before
    /// the pages.
    ///
    /// # Errors
    ///
    /// [`TabsFull`] if 64 shells are open; otherwise if `new` names a
    /// domain this mux does not have, or if that domain cannot start
    /// the pane. No tab is added then.
    pub fn create_tab(&mut self, new: NewPane) -> Result<&mut Tab> {
        self.add_shell(new, false)
    }

    /// Show `page`: go to the tab that already shows it, or open one
    /// at the end. Either way that tab is the one in front, and the
    /// shell it was opened from is remembered behind it.
    pub fn open_page(&mut self, page: Page) {
        let open = self.tabs.iter().position(|tab| tab.page() == Some(page));
        let index = if let Some(index) = open {
            index
        } else {
            let tab = self.page_tab(page);
            self.tabs.push(tab);
            self.tabs.len() - 1
        };
        self.show(index);
        self.hold_groups();
    }

    /// A new tab showing `page`, not yet in the list.
    fn page_tab(&mut self, page: Page) -> Tab {
        let tab = Tab {
            id: self.next_tab_id,
            name: None,
            // A page has no pane to focus; this id is never a pane's.
            focus: PaneId::MAX,
            root: PaneNode::Page(page),
            attention: None,
            zoomed: None,
            shell_under: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
            gutter: crate::split_gutter(1.0),
        };
        self.next_tab_id += 1;
        tab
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

    /// Focus tab `index` (0-based), in any group: it becomes its
    /// group's front, and its group the open one. Out of range is a
    /// no-op. Returns true if the focus changed.
    pub fn select_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.current_tab {
            return false;
        }
        self.show(index);
        self.hold_groups();
        true
    }

    /// Focus the next or previous tab, wrapping: round the ring of
    /// the open group's shells and then the pages. It never enters
    /// another group. `step` is +1 or -1. Returns true if the focus
    /// changed.
    pub fn cycle_tab(&mut self, step: i32) -> bool {
        let shells = self.open_group().and_then(|group| self.range_of(group));
        let pages = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.page().is_some())
            .map(|(index, _)| index);
        let ring: Vec<usize> = shells.into_iter().flatten().chain(pages).collect();
        if ring.len() < 2 {
            return false;
        }
        let Some(at) = ring.iter().position(|index| *index == self.current_tab) else {
            log::error!(
                "tab {} is in front, and it is neither a page nor in the open group; nothing is cycled",
                self.current_tab
            );
            return false;
        };
        let Some(next) = ring.get(wrap(at, step, ring.len())).copied() else {
            log::error!("a step round a ring of {} tabs fell off it", ring.len());
            return false;
        };
        self.show(next);
        self.hold_groups();
        true
    }

    /// Give the tab at `index` a name of the person's own; `None`, an
    /// empty name or one of blanks alone takes it away. A name loses
    /// its control characters and the blanks at its ends, and is cut
    /// to [`MOST_NAME_CHARS`](crate::MOST_NAME_CHARS) characters.
    /// Returns false, with nothing done, when there is no tab `index`
    /// or it is a page: a page keeps its own name.
    ///
    /// Public for the app's name field, which stores what was typed
    /// through this.
    pub fn name_tab(&mut self, index: usize, name: Option<String>) -> bool {
        let shell = self.tabs.get_mut(index).filter(|tab| tab.page().is_none());
        let Some(tab) = shell else {
            return false;
        };
        tab.name = crate::name::kept(name);
        true
    }

    /// Remove tab `index`. A page in front goes back to the shell
    /// behind it. A shell's group keeps its front: the shell that took
    /// the closed one's slot, else the group's new last; a group left
    /// with no tab goes, and the next group's front (the previous
    /// group's, for the last group) comes in front if it was on
    /// screen. Returns true when no shell remains in any tab (see
    /// [`Self::no_shells_left`]).
    pub fn close_tab(&mut self, index: usize) -> bool {
        if let Some(tab) = self.tabs.get(index) {
            if tab.page().is_some() {
                self.close_page(index);
            } else {
                self.close_shell(index);
            }
            // Closing a tab can put a different one on screen.
            self.mark_current_seen();
            self.hold_groups();
        }
        self.no_shells_left()
    }

    /// Remove the page at `index`. In front, it goes back to the shell
    /// it was opened from: no group changes.
    fn close_page(&mut self, index: usize) {
        let was_in_front = index == self.current_tab;
        self.tabs.remove(index);
        self.step_over_removed(index);
        if was_in_front && let Some(shell) = self.shell_behind() {
            self.show(shell);
        }
    }

    /// The tab at `index` has left the list: keep `current_tab` on the
    /// tab it named, or, when that was the one removed, in range.
    fn step_over_removed(&mut self, index: usize) {
        if index < self.current_tab {
            self.current_tab -= 1;
        } else {
            self.current_tab = self.current_tab.min(self.tabs.len().saturating_sub(1));
        }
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
    ///
    /// Returns the panes, of every tab, whose command ended or whose
    /// program said it was done or had failed after working: what
    /// they show of their folder may have changed.
    #[must_use]
    pub fn track_activity(&mut self) -> Vec<PaneId> {
        let current = self.current_tab;
        let mut ended = Vec::new();
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            let mut noted: Option<Attention> = None;
            for pane in tab.root.panes_mut() {
                // Drained for every tab, the one on screen included,
                // so nothing old is reported after a tab switch.
                let news = take_activity(pane);
                if news.is_some() {
                    ended.push(pane.id);
                }
                noted = noted.max(news);
            }
            if index != current
                && let Some(event) = noted
            {
                tab.note(event);
            }
        }
        ended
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

/// The place `step` places on from `at`, round a ring of `count`.
/// `count` is never 0: a caller with nothing to step round says so
/// first.
fn wrap(at: usize, step: i32, count: usize) -> usize {
    let (at, count) = (num::i64_from_usize(at), num::i64_from_usize(count));
    num::usize_from_i64((at + i64::from(step)).rem_euclid(count))
}

impl std::fmt::Debug for MuxState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MuxState").finish_non_exhaustive()
    }
}

/// What `pane` has ended since the last look, the worst first: a
/// command that finished, or a program that reports finishing its
/// work (an agent done with a turn), noted like a command that did.
fn take_activity(pane: &mut Pane) -> Option<Attention> {
    use flux_terminal::status::State;
    let mut noted: Option<Attention> = None;
    pane.drop_status_of_a_program_that_left();
    let says = pane.terminal.program_status().map(|said| said.state);
    if says != pane.said {
        let was_busy = matches!(pane.said, Some(State::Working | State::Blocked));
        noted = match says {
            Some(State::Done) if was_busy => Some(Attention::Finished),
            Some(State::Error) if was_busy => Some(Attention::Failed),
            _ => None,
        };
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
    noted
}
