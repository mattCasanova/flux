//! The one check the groups are held to, run at the end of every
//! change to the tabs, the tab in front or the groups.

use anyhow::{Result, bail, ensure};

use super::MuxState;

impl MuxState {
    /// Every clause the groups and the flat list must hold together.
    /// The error names the first that does not.
    ///
    /// # Errors
    ///
    /// If there are groups and no shell, or shells and no group; if a
    /// group holds no tab; if the groups hold more or fewer tabs than
    /// there are shells; if a page sits before a shell; if a group's
    /// front is not one of its own tabs; or if the open group's front
    /// is not the tab in front (with a page in front, the shell behind
    /// it).
    pub(crate) fn check_groups(&self) -> Result<()> {
        let shells = self.tabs.iter().filter(|tab| tab.page().is_none()).count();
        ensure!(
            self.groups.is_empty() == (shells == 0),
            "there are {} groups and {shells} shells",
            self.groups.len()
        );
        if let Some(empty) = self.groups.iter().position(|group| group.tabs == 0) {
            bail!("group {empty} holds no tab");
        }
        let held: usize = self.groups.iter().map(|group| group.tabs).sum();
        ensure!(
            held == shells,
            "the groups hold {held} tabs and there are {shells} shells"
        );
        if let Some(page) = self
            .tabs
            .iter()
            .take(shells)
            .position(|tab| tab.page().is_some())
        {
            bail!("the page at {page} sits before a shell");
        }
        for (number, (group, tabs)) in self.groups.iter().zip(self.ranges()).enumerate() {
            let mine = self
                .tabs
                .get(tabs.clone())
                .is_some_and(|tabs| tabs.iter().any(|tab| tab.id == group.front));
            ensure!(
                mine,
                "group {number}'s front, tab {}, is not one of its tabs {tabs:?}",
                group.front
            );
        }
        self.check_open_front()
    }

    /// The open group's front is the tab in front, or, with a page in
    /// front, the shell behind it.
    fn check_open_front(&self) -> Result<()> {
        let (Some(open), Some(shown)) = (self.open_group(), self.front_shell_tab()) else {
            return Ok(());
        };
        let front = self.groups.get(open).map(|group| group.front);
        let shown = self.tabs.get(shown).map(|tab| tab.id);
        ensure!(
            front == shown,
            "the open group {open}'s front is tab {front:?}, and tab {shown:?} is in front"
        );
        Ok(())
    }
}
