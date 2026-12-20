use std::path::PathBuf;

use crate::constants::MAX_TABS;
use crate::error::TabsFull;
use crate::pane::Pane;
use crate::tab::{Tab, TabId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

// Every tab, in the sidebar's order, and which one is in front. The
// rules are the old Flux's for one flat list. Its groups change all
// three: a new tab goes to the end of the open group, next and
// previous stay inside it, and a closed tab gives way to its own
// group's last. So groups replace these methods; they do not wrap
// them. It starts with one tab and is empty only once the last has
// closed, when Flux quits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mux {
    tabs: Vec<Tab>,
    current: usize,
    next_id: u64,
}

impl Mux {
    #[must_use]
    pub fn new(folder: Option<PathBuf>) -> Self {
        let mut mux = Self {
            tabs: Vec::new(),
            current: 0,
            next_id: 0,
        };
        mux.add(Pane::new(folder));
        mux
    }

    #[must_use]
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    // Its place in `tabs`.
    #[must_use]
    pub const fn current(&self) -> usize {
        self.current
    }

    #[must_use]
    pub fn current_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    // At the end of the list and in front, starting where the tab in
    // front is, as a new shell opens beside the one in use.
    pub fn new_tab(&mut self) -> Result<TabId, TabsFull> {
        if self.tabs.len() >= MAX_TABS {
            return Err(TabsFull);
        }
        let folder = self
            .current_tab()
            .and_then(|tab| tab.pane().folder().map(PathBuf::from));
        Ok(self.add(Pane::new(folder)))
    }

    // True when another tab came in front.
    pub const fn select_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.current {
            return false;
        }
        self.current = index;
        true
    }

    // Round the list and back to its other end. True when another
    // tab came in front.
    pub const fn cycle_tab(&mut self, step: Step) -> bool {
        let count = self.tabs.len();
        if count < 2 {
            return false;
        }
        self.current = match step {
            Step::Next => (self.current + 1) % count,
            Step::Previous => (self.current + count - 1) % count,
        };
        true
    }

    // The tab that takes a closed one's place in the list comes in
    // front, else the new last; closing another leaves the one in
    // front there. True when no tab is left.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if index < self.current {
                self.current -= 1;
            } else {
                self.current = self.current.min(self.tabs.len().saturating_sub(1));
            }
        }
        self.is_empty()
    }

    fn add(&mut self, pane: Pane) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.tabs.push(Tab::new(id, pane));
        self.current = self.tabs.len() - 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Mux, Step};
    use crate::error::TabsFull;
    use crate::tab::TabId;

    const HOME: &str = "/Users/someone";

    fn mux() -> Mux {
        Mux::new(Some(PathBuf::from(HOME)))
    }

    fn with_tabs(count: usize) -> Mux {
        let mut mux = mux();
        for _ in 1..count {
            mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        }
        mux
    }

    fn ids(mux: &Mux) -> Vec<u64> {
        mux.tabs().iter().map(|tab| tab.id().0).collect()
    }

    fn in_front(mux: &Mux) -> Option<u64> {
        mux.current_tab().map(|tab| tab.id().0)
    }

    #[test]
    fn a_mux_starts_with_one_tab_in_front_in_the_folder_given() {
        let mux = mux();
        assert_eq!(ids(&mux), [0]);
        assert_eq!(mux.current(), 0);
        assert!(!mux.is_empty());
        let folder = mux.current_tab().and_then(|tab| tab.pane().folder());
        assert_eq!(folder, Some(Path::new(HOME)));
    }

    #[test]
    fn a_new_tab_goes_to_the_end_and_comes_in_front() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(0));
        assert_eq!(mux.new_tab(), Ok(TabId(3)));
        assert_eq!(ids(&mux), [0, 1, 2, 3]);
        assert_eq!(in_front(&mux), Some(3));
    }

    #[test]
    fn a_new_tab_starts_where_the_tab_in_front_is() {
        let mut mux = Mux::new(Some(PathBuf::from("/Users/someone/src/flux")));
        assert_eq!(mux.new_tab(), Ok(TabId(1)));
        let folders: Vec<_> = mux.tabs().iter().map(|tab| tab.pane().folder()).collect();
        assert_eq!(folders, [Some(Path::new("/Users/someone/src/flux")); 2]);
        let mut nowhere = Mux::new(None);
        assert_eq!(nowhere.new_tab(), Ok(TabId(1)));
        assert_eq!(nowhere.tabs()[1].pane().folder(), None);
    }

    #[test]
    fn the_sixty_fifth_tab_is_refused_and_nothing_changes() {
        let mut mux = with_tabs(64);
        assert!(mux.select_tab(10));
        let before = mux.clone();
        assert_eq!(mux.new_tab(), Err(TabsFull));
        assert_eq!(mux, before);
    }

    #[test]
    fn selecting_a_tab_brings_it_in_front() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(0));
        assert_eq!(in_front(&mux), Some(0));
    }

    #[test]
    fn selecting_the_tab_in_front_or_one_that_is_not_there_changes_nothing() {
        let mut mux = with_tabs(3);
        assert!(!mux.select_tab(2));
        assert!(!mux.select_tab(3));
        assert_eq!(in_front(&mux), Some(2));
    }

    #[test]
    fn next_and_previous_go_round_the_list_and_back_to_its_other_end() {
        let mut mux = with_tabs(3);
        assert!(mux.cycle_tab(Step::Next));
        assert_eq!(in_front(&mux), Some(0), "past the last is the first");
        assert!(mux.cycle_tab(Step::Next));
        assert_eq!(in_front(&mux), Some(1));
        assert!(mux.cycle_tab(Step::Previous));
        assert!(mux.cycle_tab(Step::Previous));
        assert_eq!(in_front(&mux), Some(2), "before the first is the last");
    }

    #[test]
    fn with_one_tab_there_is_no_next_or_previous() {
        let mut mux = mux();
        assert!(!mux.cycle_tab(Step::Next));
        assert!(!mux.cycle_tab(Step::Previous));
        assert_eq!(in_front(&mux), Some(0));
    }

    #[test]
    fn closing_the_tab_in_front_brings_the_one_that_takes_its_place() {
        let mut mux = with_tabs(3);
        assert!(mux.select_tab(1));
        assert!(!mux.close_tab(1));
        assert_eq!(ids(&mux), [0, 2]);
        assert_eq!(in_front(&mux), Some(2));
    }

    #[test]
    fn closing_the_last_tab_in_the_list_brings_the_new_last() {
        let mut mux = with_tabs(3);
        assert!(!mux.close_tab(2));
        assert_eq!(in_front(&mux), Some(1));
    }

    #[test]
    fn closing_another_tab_leaves_the_one_in_front_there() {
        let mut before = with_tabs(3);
        assert!(!before.close_tab(0));
        assert_eq!(in_front(&before), Some(2), "one before it closed");
        let mut after = with_tabs(3);
        assert!(after.select_tab(0));
        assert!(!after.close_tab(2));
        assert_eq!(in_front(&after), Some(0), "one after it closed");
    }

    #[test]
    fn closing_the_only_tab_leaves_none() {
        let mut mux = mux();
        assert!(mux.close_tab(0));
        assert!(mux.is_empty());
        assert_eq!(mux.current_tab(), None);
    }

    #[test]
    fn closing_a_tab_that_is_not_there_changes_nothing() {
        let mut mux = with_tabs(2);
        let before = mux.clone();
        assert!(!mux.close_tab(2));
        assert_eq!(mux, before);
    }

    #[test]
    fn an_id_is_never_used_again() {
        let mut mux = with_tabs(2);
        assert!(!mux.close_tab(1));
        assert_eq!(mux.new_tab(), Ok(TabId(2)));
        assert_eq!(ids(&mux), [0, 2]);
    }

    #[test]
    fn a_new_tab_after_the_last_closed_is_alone_and_in_front() {
        let mut mux = mux();
        assert!(mux.close_tab(0));
        assert_eq!(mux.new_tab(), Ok(TabId(1)));
        assert_eq!(in_front(&mux), Some(1));
    }
}
