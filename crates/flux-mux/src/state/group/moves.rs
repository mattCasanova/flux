//! The tab on screen moved one place up or down the list, and a shell
//! leaving its group: closed, or stepped over its group's edge into
//! the group beside it. Both keep the group's front by one rule: the
//! shell that took the leaver's slot, if it is in the same group,
//! else the group's new last; and a group left with no tab goes.

use super::MuxState;

impl MuxState {
    /// Move the tab on screen one place up (`step` -1) or down (1) the
    /// list. Inside its group it changes places with its neighbour. At
    /// its group's edge the list stays as it is, and the tab joins the
    /// group beyond that edge as its front: the boundary moves past
    /// it. Either way it stays on screen. Returns false, and does
    /// nothing, at either end of the list, with a page or no tab in
    /// front, or for any other `step` or a shell in no group, which
    /// are bugs elsewhere and said.
    pub fn step_tab(&mut self, step: i32) -> bool {
        let up = match step {
            -1 => true,
            1 => false,
            _ => {
                log::error!("a tab was to move {step} places; it moves one, up or down");
                return false;
            }
        };
        let index = self.current_tab;
        let Some(id) = self
            .tabs
            .get(index)
            .filter(|tab| tab.page().is_none())
            .map(|tab| tab.id)
        else {
            return false;
        };
        let Some((group, tabs)) = self
            .group_at(index)
            .and_then(|group| Some((group, self.range_of(group)?)))
        else {
            log::error!("shell tab {id} is in no group; it does not move");
            return false;
        };
        // A shell is on screen, so none is remembered behind a page;
        // were one, it is held by its id, which a move leaves as it is.
        let beside = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        let moved = match beside.filter(|place| tabs.contains(place)) {
            Some(place) => self.trade_places(index, place),
            None => self.hop(group, index, up),
        };
        if moved {
            self.hold_groups();
        }
        moved
    }

    /// The tab on screen, at `index`, and the tab at `place` beside it
    /// change places, and it stays on screen. Counts and fronts do not
    /// change: a front is an id. False when either is not there, which
    /// is a bug elsewhere and is said.
    fn trade_places(&mut self, index: usize, place: usize) -> bool {
        let first = index.min(place);
        let Some(pair) = self.tabs.get_mut(first..=first + 1) else {
            log::error!(
                "tabs {index} and {place} were to change places, and there are {} tabs",
                self.tabs.len()
            );
            return false;
        };
        pair.reverse();
        self.current_tab = place;
        true
    }

    /// The tab at `index`, the first (`up`) or last tab of group
    /// `from`, joins the group beyond that edge, as its front. The list
    /// stays as it is: only the boundary between the two groups moves.
    /// False, with nothing done, when there is no group beyond.
    fn hop(&mut self, from: usize, index: usize, up: bool) -> bool {
        let to = if up {
            from.checked_sub(1)
        } else {
            Some(from + 1)
        };
        let Some(to) = to.filter(|to| *to < self.groups.len()) else {
            return false;
        };
        let Some(id) = self.tabs.get(index).map(|tab| tab.id) else {
            log::error!(
                "tab {index} was to join group {to}, and there are {} tabs",
                self.tabs.len()
            );
            return false;
        };
        // Once the tab has joined `to`, the groups count its slot
        // there. Up, `from` starts one place on, and its first slot is
        // held by the tab after; down, nothing holds `from`'s last
        // slot, and its new last is the tab before.
        self.join(to, id);
        let slot = if up { index + 1 } else { index };
        self.leave_group(from, slot, id);
        true
    }

    /// Tab `id`, beside group `to`, joins it as its front.
    fn join(&mut self, to: usize, id: u64) {
        match self.groups.get_mut(to) {
            Some(group) => {
                group.tabs += 1;
                group.front = id;
            }
            None => log::error!("tab {id} was to join group {to}, which is not there"),
        }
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

    /// Take the tab with id `id` out of group `group`'s count. `index`
    /// is where the slot it leaves stands now, as the groups count the
    /// list: closed, the place it left; stepped up into the group
    /// before, the group's first place, one on from the tab; stepped
    /// down, the tab's own place, past the group's new end. If the
    /// tab was the front, the shell at `index` takes over, or the
    /// group's new last when `index` is past its end. Returns the
    /// group's front after it, or `None` when the group had no other
    /// tab and has gone. A group that held no tab, or is not there,
    /// is a bug elsewhere: it is said, and `None` returned.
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
