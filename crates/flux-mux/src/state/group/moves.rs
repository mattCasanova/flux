//! A shell leaving its group: closed, or moved to another group.
//! Both keep the group's front by one rule: the shell that took the
//! leaver's slot, if it is in the same group, else the group's new
//! last; and a group left with no tab goes.

use super::{MuxState, wrap};

impl MuxState {
    /// Move the tab on screen to the end of the next (`step` 1) or
    /// previous (-1) group, wrapping. It stays on screen, so that
    /// group becomes the open one, and its front. Returns false, and
    /// does nothing, with one group, or with a page in front (there is
    /// no shell on screen to move).
    pub fn move_tab(&mut self, step: i32) -> bool {
        let index = self.current_tab;
        let Some(from) = self.group_at(index) else {
            return false;
        };
        // With one group, the next is the same one.
        let to = wrap(from, step, self.groups.len());
        let Some(end) = self
            .range_of(to)
            .filter(|_| to != from)
            .map(|dest| dest.end)
        else {
            return false;
        };
        // A destination further down the list ends one place higher
        // once the tab has left, and moves up one group if the tab's
        // own group goes.
        let below = index < end;
        let at = if below { end - 1 } else { end };
        let tab = self.tabs.remove(index);
        let id = tab.id;
        let source_went = self.leave_group(from, index, id).is_none();
        self.tabs.insert(at, tab);
        let to = if source_went && below { to - 1 } else { to };
        match self.groups.get_mut(to) {
            Some(group) => {
                group.tabs += 1;
                group.front = id;
            }
            None => log::error!("tab {id} moved to group {to}, which is not there"),
        }
        self.current_tab = at;
        self.hold_groups();
        true
    }

    /// Remove the shell at `index` from the list and from its group.
    /// The tab on screen stays on screen, unless it is the one closed:
    /// then its group's new front comes in front, or, when the group
    /// went, the next group's front (the previous group's, for the
    /// last group). The shell remembered behind a page follows the
    /// same way, so the open group does not change by itself.
    pub(in crate::state) fn close_shell(&mut self, index: usize) {
        let (on_screen, Some(id)) = (
            index == self.current_tab,
            self.tabs.get(index).map(|tab| tab.id),
        ) else {
            return;
        };
        let group = self.group_at(index);
        self.tabs.remove(index);
        self.step_over_removed(index);
        let Some(group) = group else {
            log::error!("shell tab {id} was in no group; it is closed all the same");
            return;
        };
        let was_front = self.groups.get(group).is_some_and(|g| g.front == id);
        let next = match self.leave_group(group, index, id) {
            Some(front) => Some(front),
            None => self.neighbour_front(group),
        };
        if !was_front {
            return;
        }
        if self.behind_page == Some(id) {
            self.behind_page = next;
        }
        if on_screen && let Some(next) = next {
            match self.tabs.iter().position(|tab| tab.id == next) {
                Some(place) => self.current_tab = place,
                None => log::error!("tab {next} was to come in front, and it is not in the list"),
            }
        }
    }

    /// Take the tab with id `id`, which stood at `index`, out of group
    /// `group`'s count (the tab has already left the list). Returns
    /// the group's front after it, or `None` when the group had no
    /// other tab and has gone. A group that held no tab, or is not
    /// there, is a bug elsewhere: it is said, and `None` returned.
    fn leave_group(&mut self, group: usize, index: usize, id: u64) -> Option<u64> {
        let Some(held) = self.groups.get(group).map(|g| g.tabs) else {
            log::error!("tab {id} left group {group}, which is not there");
            return None;
        };
        let left = held.checked_sub(1).unwrap_or_else(|| {
            log::error!("tab {id} left group {group}, which held no tab; the group goes");
            0
        });
        if left == 0 {
            self.groups.remove(group);
            return None;
        }
        let start: usize = self.groups.iter().take(group).map(|g| g.tabs).sum();
        let taker = index.min(start + left - 1);
        let taker = self.tabs.get(taker).map(|tab| tab.id);
        let mine = self.groups.get_mut(group)?;
        mine.tabs = left;
        if mine.front == id
            && let Some(taker) = taker
        {
            mine.front = taker;
        }
        Some(mine.front)
    }

    /// When group `gone` has gone: the front of the group that now
    /// stands in its place, else of the one before it. `None` when no
    /// group is left.
    fn neighbour_front(&self, gone: usize) -> Option<u64> {
        let neighbour = self.groups.get(gone).or_else(|| {
            gone.checked_sub(1)
                .and_then(|before| self.groups.get(before))
        });
        neighbour.map(|group| group.front)
    }
}

#[cfg(test)]
mod tests {
    use flux_testlog::{at, logged};
    use log::Level;

    use crate::MuxState;
    use crate::state::Group;

    /// A tab leaving a group that held none, or one that is not there,
    /// is a bug elsewhere: it is said, and no group is left to hold it.
    #[test]
    fn a_tab_leaving_a_group_of_none_is_said() {
        let mut mux = MuxState::new();
        mux.groups = vec![Group::new(None, 0, 7)];
        let (front, log) = logged(|| mux.leave_group(0, 0, 7));
        assert_eq!(front, None);
        assert!(mux.groups.is_empty());
        assert_eq!(
            at(&log, Level::Error),
            ["tab 7 left group 0, which held no tab; the group goes"]
        );

        let (front, log) = logged(|| mux.leave_group(0, 0, 7));
        assert_eq!(front, None);
        assert_eq!(
            at(&log, Level::Error),
            ["tab 7 left group 0, which is not there"]
        );
    }
}
