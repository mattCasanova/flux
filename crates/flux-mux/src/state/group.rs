//! Tab groups. Each shell is in one group, and the flat list of tabs
//! is always the shells of group 0, then of group 1, and so on, then
//! the pages: a group is a count of shells, and its tabs are its
//! share of the list. The open group is not stored: it is the group
//! of the tab in front, or of the shell behind a page in front.

use std::ops::Range;

use anyhow::{Context, Result, ensure};

use super::{GroupsFull, MAX_GROUPS, MuxState, wrap};
use crate::pane::NewPane;
use crate::tab::Tab;

mod check;
mod moves;

/// The most characters a group's name keeps.
pub(crate) const MOST_NAME_CHARS: usize = 64;

/// One group of shells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Group {
    /// What the group is called. `None` is "by its number".
    name: Option<String>,
    /// How many shells it holds: its share of the flat list.
    tabs: usize,
    /// The id of its tab last in front, shown again when the group
    /// comes forward. An id, not a place, so that a close elsewhere
    /// cannot make it name another tab.
    front: u64,
}

impl Group {
    /// A group of `tabs` shells, called `name`, whose tab in front is
    /// the one with id `front`.
    pub(crate) const fn new(name: Option<String>, tabs: usize, front: u64) -> Self {
        Self { name, tabs, front }
    }
}

/// One group, as the sidebar and the keys see it.
///
/// Its places are in the flat list of tabs, good until the next change
/// to the tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupView<'a> {
    /// Its name; `None` until it is given one.
    pub name: Option<&'a str>,
    /// Its tabs: their places in [`MuxState::tabs`].
    pub tabs: Range<usize>,
    /// The place in [`MuxState::tabs`] of its tab last in front.
    pub front: usize,
}

impl MuxState {
    /// The open group: the group of the tab in front, or, with a page
    /// in front, of the shell behind it. `None` when no shell is left.
    #[must_use]
    pub fn open_group(&self) -> Option<usize> {
        self.group_at(self.front_shell_tab()?)
    }

    /// Every group, in order: its name, its tabs and its front tab.
    #[must_use]
    pub fn groups(&self) -> Vec<GroupView<'_>> {
        self.groups
            .iter()
            .zip(self.ranges())
            .map(|(group, tabs)| GroupView {
                name: group.name.as_deref(),
                front: self.place_of_front(group, &tabs),
                tabs,
            })
            .collect()
    }

    /// Show the `n`th tab (from 0) of the open group. Past the group's
    /// end does nothing. With a page in front it leaves the page.
    /// Returns true if the focus changed.
    pub fn select_in_group(&mut self, n: usize) -> bool {
        let tab = self
            .open_group()
            .and_then(|group| self.range_of(group))
            .and_then(|mut tabs| tabs.nth(n));
        tab.is_some_and(|index| self.select_tab(index))
    }

    /// Bring group `k` (from 0) forward: show its front tab. With a
    /// page in front it leaves the page. Returns true if the focus
    /// changed; false when there is no group `k` or it is already in
    /// front.
    pub fn select_group(&mut self, k: usize) -> bool {
        let front = self
            .groups
            .get(k)
            .zip(self.range_of(k))
            .map(|(group, tabs)| self.place_of_front(group, &tabs));
        front.is_some_and(|index| self.select_tab(index))
    }

    /// Bring the next (`step` 1) or previous (-1) group forward,
    /// wrapping, counted from the open group. With one group there is
    /// nowhere to go: returns false.
    pub fn cycle_group(&mut self, step: i32) -> bool {
        let count = self.groups.len();
        match self.open_group() {
            Some(open) if count > 1 => self.select_group(wrap(open, step, count)),
            _ => false,
        }
    }

    /// Start `new` in a new group of its own, right after the open
    /// one (first, with no shell left), and put it on screen.
    ///
    /// # Errors
    ///
    /// [`GroupsFull`](crate::GroupsFull) if nine groups are open
    /// ([`MAX_GROUPS`]); then as [`Self::create_tab`]:
    /// [`TabsFull`](crate::TabsFull) if the most tabs are open, or the
    /// shell does not start. No group is added and no shell started
    /// for the first two.
    pub fn create_group(&mut self, new: NewPane) -> Result<&mut Tab> {
        ensure!(self.groups.len() < MAX_GROUPS, GroupsFull);
        self.add_shell(new, true)
    }

    /// Name group `k`. `None`, an empty name or one of blanks alone
    /// gives it back its number; a name is cut to 64 characters
    /// (`MOST_NAME_CHARS`). Returns false when there is no group `k`.
    pub fn name_group(&mut self, k: usize, name: Option<String>) -> bool {
        let Some(group) = self.groups.get_mut(k) else {
            return false;
        };
        group.name = name
            .map(|name| name.chars().take(MOST_NAME_CHARS).collect::<String>())
            .filter(|name| !name.trim().is_empty());
        self.hold_groups();
        true
    }

    /// Put the shells, just restored, into `groups`.
    pub(crate) fn set_groups(&mut self, groups: Vec<Group>) {
        self.groups = groups;
        self.hold_groups();
    }

    /// Start `new` in a tab of its own and put it on screen: at the
    /// end of the open group, or, when `own_group`, as a new group
    /// right after it. With no shell left it makes group 0, before
    /// the pages.
    pub(super) fn add_shell(&mut self, new: NewPane, own_group: bool) -> Result<&mut Tab> {
        let tab = self.shell_tab(new)?;
        let id = tab.id;
        let open = self
            .open_group()
            .and_then(|group| Some((group, self.range_of(group)?.end)));
        let at = match open {
            Some((group, end)) if own_group => {
                self.groups.insert(group + 1, Group::new(None, 1, id));
                end
            }
            Some((group, end)) => {
                if let Some(open) = self.groups.get_mut(group) {
                    open.tabs += 1;
                }
                end
            }
            None => {
                self.groups.insert(0, Group::new(None, 1, id));
                0
            }
        };
        self.tabs.insert(at, tab);
        self.show(at);
        self.hold_groups();
        self.tabs
            .get_mut(at)
            .context("the tab just added is not there")
    }

    /// Put tab `index` on screen: the one way a tab comes in front. A
    /// shell becomes its group's front, and no shell is behind a page
    /// any more; a page remembers the shell it was reached from, so
    /// that the open group stays the one it was.
    pub(super) fn show(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else {
            log::error!(
                "tab {index} was to be shown, and there are {} tabs",
                self.tabs.len()
            );
            return;
        };
        let id = tab.id;
        if tab.page().is_some() {
            if let Some(shell) = self.focused_tab().filter(|tab| tab.page().is_none()) {
                self.behind_page = Some(shell.id);
            }
        } else {
            self.behind_page = None;
            if let Some(group) = self.group_at(index).and_then(|g| self.groups.get_mut(g)) {
                group.front = id;
            }
        }
        self.current_tab = index;
        self.mark_current_seen();
    }

    /// Run the check, and log the first clause that does not hold.
    pub(super) fn hold_groups(&self) {
        if let Err(e) = self.check_groups() {
            log::error!("the tab groups do not hold: {e:#}");
        }
    }

    /// The places of each group's tabs, in order.
    fn ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.groups.iter().scan(0, |start, group| {
            let tabs = *start..*start + group.tabs;
            *start = tabs.end;
            Some(tabs)
        })
    }

    /// The places of group `group`'s tabs.
    pub(super) fn range_of(&self, group: usize) -> Option<Range<usize>> {
        self.ranges().nth(group)
    }

    /// The group that holds the tab at `index`; `None` for a page.
    fn group_at(&self, index: usize) -> Option<usize> {
        self.ranges().position(|tabs| tabs.contains(&index))
    }

    /// The place of `group`'s front tab, whose tabs are at `tabs`.
    /// One that is not there is a bug elsewhere (the check says so
    /// too): it is logged, and the group's first tab stands in.
    fn place_of_front(&self, group: &Group, tabs: &Range<usize>) -> usize {
        self.tabs
            .iter()
            .position(|tab| tab.id == group.front)
            .unwrap_or_else(|| {
                log::error!(
                    "a group's front, tab {}, is not in the list; its first tab stands in",
                    group.front
                );
                tabs.start
            })
    }
}

#[cfg(test)]
impl MuxState {
    /// For tests: make group `group` hold `tabs` tabs with the tab
    /// `front` in front, whether or not that is true.
    pub(crate) fn force_group(&mut self, group: usize, tabs: usize, front: u64) {
        let group = self.groups.get_mut(group).expect("a group to force");
        group.tabs = tabs;
        group.front = front;
    }

    /// For tests: remember `id` behind a page, whether or not that is
    /// true.
    pub(crate) const fn force_behind(&mut self, id: Option<u64>) {
        self.behind_page = id;
    }
}
