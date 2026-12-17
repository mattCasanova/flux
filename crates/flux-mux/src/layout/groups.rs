//! The saved file's list of groups: what is written for the groups a
//! mux has, what a file must hold for its list to be read, and the
//! groups built from it.
//!
//! The list is written only when there is more than one group or a
//! group has a name, and then the file is [`GROUPS_VERSION`]. One
//! unnamed group writes no list, and the file is today's, byte for
//! byte, at [`LAYOUT_VERSION`].

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::{LAYOUT_VERSION, Layout};
use crate::state::{Group, MAX_GROUPS, MAX_TABS, MOST_NAME_CHARS};
use crate::{GroupView, MuxState, Tab};

/// The format written when the shells are in more than one group or
/// a group has a name: [`LAYOUT_VERSION`]'s, and a list of groups.
pub(super) const GROUPS_VERSION: u32 = 2;

/// One group in the file: its name, how many of the file's tabs it
/// holds (the groups take the tabs in order), and which of them was
/// last in front.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroupLayout {
    /// Its name; absent for a group known by its number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    /// How many tabs it holds.
    pub(super) tabs: usize,
    /// The place among its tabs of the one last in front. Absent for
    /// the first, and always absent for the group that holds the
    /// layout's `current_tab`: there that tab is in front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) front: Option<usize>,
}

impl GroupLayout {
    /// The place among its tabs of the one last in front: absent
    /// means the first, as the file is written.
    const fn front_place(&self) -> usize {
        match self.front {
            Some(place) => place,
            None => 0,
        }
    }
}

impl Layout {
    /// The version and the list go together: version 1 has no list,
    /// version 2 has one.
    pub(super) fn check_version(&self) -> Result<()> {
        match (self.version, &self.groups) {
            (LAYOUT_VERSION, None) | (GROUPS_VERSION, Some(_)) => Ok(()),
            (LAYOUT_VERSION, Some(_)) => {
                bail!(
                    "a version {LAYOUT_VERSION} layout has a list of groups; groups came in version {GROUPS_VERSION}"
                )
            }
            (GROUPS_VERSION, None) => {
                bail!("a version {GROUPS_VERSION} layout has no list of groups")
            }
            (other, _) => bail!(
                "layout version {other} is not one this Flux reads (it reads {LAYOUT_VERSION} and {GROUPS_VERSION})"
            ),
        }
    }

    /// The list, if there is one, describes the file's tabs. Run once
    /// `current_tab` is known to name a tab, and the tabs are no more
    /// than [`MAX_TABS`].
    ///
    /// No count is added before it is held to [`MAX_TABS`], and the
    /// sum stops once it passes the tabs, so no add can overflow.
    pub(super) fn check_groups(&self) -> Result<()> {
        let Some(groups) = &self.groups else {
            return Ok(());
        };
        ensure!(!groups.is_empty(), "the list of groups is empty");
        ensure!(
            groups.len() <= MAX_GROUPS,
            "the layout has {} groups; the most allowed is {MAX_GROUPS}",
            groups.len()
        );
        let mut start = 0;
        for (number, group) in groups.iter().enumerate() {
            check_group(group).with_context(|| format!("in group {number}"))?;
            let tabs = start..start + group.tabs;
            ensure!(
                tabs.end <= self.tabs.len(),
                "the groups hold more than the layout's {} tabs",
                self.tabs.len()
            );
            ensure!(
                group.front.is_none() || !tabs.contains(&self.current_tab),
                "group {number} holds the tab in front, and names a front of its own"
            );
            start = tabs.end;
        }
        ensure!(
            start == self.tabs.len(),
            "the groups hold {start} tabs, and the layout has {}",
            self.tabs.len()
        );
        Ok(())
    }

    /// The groups `self` describes, over `tabs`, the tabs built from
    /// it: one unnamed group when it has no list. Run on a checked
    /// layout (a restore checks it first), whose counts sum to the
    /// tabs, so no add here can overflow.
    pub(super) fn groups_over(&self, tabs: &[Tab]) -> Result<Vec<Group>> {
        let id = |place: usize| {
            tabs.get(place)
                .map(|tab| tab.id)
                .with_context(|| format!("tab {place} is not among the {} built", tabs.len()))
        };
        let Some(groups) = &self.groups else {
            return Ok(vec![Group::new(None, tabs.len(), id(self.current_tab)?)]);
        };
        let mut start = 0;
        let mut built = Vec::with_capacity(groups.len());
        for group in groups {
            let mine = start..start + group.tabs;
            let front = if mine.contains(&self.current_tab) {
                self.current_tab
            } else {
                start + group.front_place()
            };
            built.push(Group::new(group.name.clone(), group.tabs, id(front)?));
            start = mine.end;
        }
        Ok(built)
    }
}

/// One group's own fields: some tabs, a front among them, a name
/// that is not blank and not too long.
fn check_group(group: &GroupLayout) -> Result<()> {
    ensure!(group.tabs > 0, "a group holds no tabs");
    ensure!(
        group.tabs <= MAX_TABS,
        "a group holds {} tabs; a layout holds at most {MAX_TABS}",
        group.tabs
    );
    if let Some(front) = group.front {
        ensure!(
            front < group.tabs,
            "the front is tab {front}, and the group holds {}",
            group.tabs
        );
    }
    if let Some(name) = &group.name {
        ensure!(!name.trim().is_empty(), "the name is blank");
        let chars = name.chars().count();
        ensure!(
            chars <= MOST_NAME_CHARS,
            "the name is {chars} characters; the most is {MOST_NAME_CHARS}"
        );
    }
    Ok(())
}

/// The list to write for `mux`'s groups, given `kept`, the places of
/// the tabs in the picture (a tab that could not be pictured is left
/// out, and so is a group with none in it). `None` for one unnamed
/// group: the file is then today's.
pub(super) fn written(mux: &MuxState, kept: &[usize]) -> Option<Vec<GroupLayout>> {
    let views = mux.groups();
    if let [only] = views.as_slice()
        && only.name.is_none()
    {
        return None;
    }
    let open = mux.open_group();
    let list = views
        .iter()
        .enumerate()
        .filter_map(|(number, view)| {
            let mine: Vec<usize> = kept
                .iter()
                .copied()
                .filter(|place| view.tabs.contains(place))
                .collect();
            if mine.is_empty() {
                return None;
            }
            let front = if Some(number) == open {
                None
            } else {
                front_of(view, &mine)
            };
            Some(GroupLayout {
                name: view.name.map(str::to_owned),
                tabs: mine.len(),
                front,
            })
        })
        .collect();
    Some(list)
}

/// `view`'s front as a place among `mine`, its tabs in the picture;
/// `None` for the first. A front not in the picture is said, and the
/// first stands in.
fn front_of(view: &GroupView<'_>, mine: &[usize]) -> Option<usize> {
    match mine.iter().position(|place| *place == view.front) {
        Some(0) => None,
        Some(place) => Some(place),
        None => {
            log::error!(
                "a group's front, tab {}, is not in the saved layout; its first tab stands in",
                view.front
            );
            None
        }
    }
}
