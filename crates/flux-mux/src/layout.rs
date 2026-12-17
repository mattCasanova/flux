//! A saveable picture of the tabs: their groups, names, splits and
//! focus, and the folder each shell was in. Plain data with no live
//! shell in it, so it can be written to a file and read back.
//!
//! [`MuxState::layout`] takes the picture; [`MuxState::restore`]
//! rebuilds tabs from one, starting a fresh shell for each pane. What
//! a shell was running, and its scrollback, are not kept.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::state::{Group, MAX_TABS};
use crate::{MuxState, NewPane, Pane, PaneNode, SplitAxis, Tab};
use flux_terminal::PaneId;
use flux_types::Rect;
use groups::{GROUPS_VERSION, GroupLayout};

mod groups;

/// The format of a file with no groups: the shells in one group with
/// no name.
///
/// It is the file as it was before groups, byte for byte. With groups
/// it is 2 (`GROUPS_VERSION`). A file with any other number is refused:
/// guessing at a newer format could open the wrong thing.
pub const LAYOUT_VERSION: u32 = 1;

/// Most panes one tab may hold.
pub const MAX_PANES_PER_TAB: usize = 32;
/// Most panes a whole layout may hold. A file is read from disk and
/// each pane starts a process, so a bad file must not be able to start
/// more than this; nor more tabs than the mux holds (`MAX_TABS`).
pub const MAX_PANES: usize = 128;
/// The smallest and largest share a split may give its first child.
/// Outside this a pane is too thin to see or to reach.
pub const RATIO_RANGE: std::ops::RangeInclusive<f32> = 0.05..=0.95;
/// Largest layout file read, in bytes. A real one is a few kilobytes.
pub const MAX_FILE_BYTES: usize = 1024 * 1024;

/// Every tab, which one was on screen, and the groups they are in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// The format's number: [`LAYOUT_VERSION`], or 2 when there is a
    /// list of groups.
    pub version: u32,
    /// Index into `tabs` of the tab on screen.
    pub current_tab: usize,
    /// The groups, in order, each taking its count of `tabs` in turn.
    /// Absent for one group with no name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<GroupLayout>>,
    /// The tabs, in order.
    pub tabs: Vec<TabLayout>,
}

/// One tab. Panes are numbered in the order the tree lists them:
/// first child before second, all the way down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabLayout {
    /// Number of the pane with focus.
    pub focus: usize,
    /// True when the focused pane is shown alone. (Only the focused
    /// pane can be zoomed, so there is no second number to get wrong.)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub zoomed: bool,
    /// The name the person gave the tab; absent when it has none, so
    /// a file with no names is what it was before names. No version
    /// number moves for it: a Flux from before names refuses a file
    /// that holds one (it knows no such field), sets the file aside as
    /// `last.toml.bad` and starts fresh, as a new version would make
    /// it do. Private: only this crate builds a `TabLayout`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// The tab's tree of splits and panes.
    pub root: NodeLayout,
}

/// A pane, or two sub-trees side by side or stacked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NodeLayout {
    /// One shell.
    Pane {
        /// The folder its shell was in, when the shell reported one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<PathBuf>,
    },
    /// Two sub-trees sharing the space.
    Split {
        /// Side by side or stacked.
        axis: SplitAxis,
        /// The first child's share of the space, between 0 and 1.
        ratio: f32,
        /// The left or top child.
        first: Box<Self>,
        /// The right or bottom child.
        second: Box<Self>,
    },
}

impl NodeLayout {
    /// The picture of `node`, its shells alone. A surface is written as
    /// nothing, and a split with nothing for one side as its other side
    /// alone: the shells keep their ratios among themselves, and the
    /// room a surface had goes back to them. `Ok(None)` for a node that
    /// holds no shell. The page, as the error, if one is anywhere in
    /// it: a page is not part of a saved layout, and there is no pane
    /// to write in its place.
    fn of(node: &PaneNode) -> Result<Option<Self>, crate::Page> {
        match node {
            PaneNode::Leaf(pane) => Ok(Some(Self::Pane {
                cwd: pane.folder().map(Path::to_path_buf),
            })),
            PaneNode::Surface(_) => Ok(None),
            PaneNode::Split {
                axis,
                ratio,
                first,
                second,
            } => Ok(match (Self::of(first)?, Self::of(second)?) {
                (Some(first), Some(second)) => Some(Self::Split {
                    axis: *axis,
                    ratio: *ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(side), None) | (None, Some(side)) => Some(side),
                (None, None) => None,
            }),
            PaneNode::Page(page) => Err(*page),
        }
    }

    fn pane_count(&self) -> usize {
        match self {
            Self::Pane { .. } => 1,
            Self::Split { first, second, .. } => first.pane_count() + second.pane_count(),
        }
    }

    fn check_ratios(&self) -> Result<()> {
        if let Self::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            ensure!(
                RATIO_RANGE.contains(ratio),
                "a split's ratio is {ratio}; it must be from {} to {}",
                RATIO_RANGE.start(),
                RATIO_RANGE.end()
            );
            first.check_ratios()?;
            second.check_ratios()?;
        }
        Ok(())
    }
}

impl TabLayout {
    /// The picture of shell tab `tab`. `None`, and said so, when it
    /// has no true picture (a page among its panes, or no shell at
    /// all): it is left out sooner than written down wrong.
    fn of(tab: &Tab) -> Option<Self> {
        let root = match NodeLayout::of(&tab.root) {
            Ok(Some(root)) => root,
            Ok(None) => {
                log::error!(
                    "tab {} holds no shell; it is left out of the saved layout",
                    tab.id
                );
                return None;
            }
            Err(page) => {
                log::error!(
                    "tab {} has the {page:?} page among its panes; it is left out of the saved layout",
                    tab.id
                );
                return None;
            }
        };
        let ids = tab.root.ids();
        let number = |id: PaneId| ids.iter().position(|other| *other == id);
        Some(Self {
            // A tab's focus is always one of its panes; were it not,
            // say so and fall back to the first, which is at least a
            // pane that exists.
            focus: number(tab.focus).unwrap_or_else(|| {
                log::error!("tab {} focuses a pane it does not hold", tab.id);
                0
            }),
            zoomed: tab.is_zoomed(),
            name: tab.name.clone(),
            root,
        })
    }
}

impl Layout {
    /// Check that the picture describes something that can be built.
    /// Everything [`MuxState::restore`] relies on is checked here, so
    /// that it never has to guess.
    ///
    /// # Errors
    ///
    /// If the version is not one this Flux reads, or does not go with
    /// the list of groups; if there are no tabs, or more tabs or panes
    /// than the limits; if the current tab or a tab's focus names
    /// something that is not there; if a tab with one pane is zoomed;
    /// if a split's ratio is out of range; if a tab's name is blank,
    /// longer than 64 characters or holds a control character; or if
    /// the list of groups holds more than nine groups, a group's name
    /// is bad in the same way, or the list does not describe the tabs.
    /// The error says which.
    pub fn validate(&self) -> Result<()> {
        self.check_version()?;
        ensure!(!self.tabs.is_empty(), "the layout has no tabs");
        ensure!(
            self.tabs.len() <= MAX_TABS,
            "the layout has {} tabs; the most allowed is {MAX_TABS}",
            self.tabs.len()
        );
        ensure!(
            self.current_tab < self.tabs.len(),
            "the layout shows tab {} but has only {}",
            self.current_tab,
            self.tabs.len()
        );
        let total: usize = self.tabs.iter().map(|tab| tab.root.pane_count()).sum();
        ensure!(
            total <= MAX_PANES,
            "the layout has {total} panes in all; the most allowed is {MAX_PANES}"
        );
        for (index, tab) in self.tabs.iter().enumerate() {
            let panes = tab.root.pane_count();
            ensure!(
                panes <= MAX_PANES_PER_TAB,
                "tab {index} has {panes} panes; the most allowed is {MAX_PANES_PER_TAB}"
            );
            ensure!(
                tab.focus < panes,
                "tab {index} focuses pane {} but has only {panes}",
                tab.focus
            );
            ensure!(
                !tab.zoomed || panes > 1,
                "tab {index} is zoomed but has only one pane"
            );
            tab.root
                .check_ratios()
                .with_context(|| format!("in tab {index}"))?;
            if let Some(name) = &tab.name {
                crate::name::check(name).with_context(|| format!("in tab {index}"))?;
            }
        }
        self.check_groups()
    }

    /// The layout as the text of a TOML file. Checked first, so that
    /// what is written is always something [`Self::from_toml`] reads
    /// back: more tabs or panes than the limits is an error here, at
    /// save time, not a lost session at the next launch.
    ///
    /// # Errors
    ///
    /// If [`Self::validate`] refuses the layout, if it cannot be
    /// written as TOML, or if the text is longer than
    /// [`Self::from_toml`] will read.
    pub fn to_toml(&self) -> Result<String> {
        self.validate().context("this layout cannot be saved")?;
        let text = toml::to_string(self).context("could not write the layout as TOML")?;
        // A shell can report any folder name it likes, however long.
        ensure!(
            text.len() <= MAX_FILE_BYTES,
            "this layout cannot be saved: it is {} bytes; the most read back is {MAX_FILE_BYTES}",
            text.len()
        );
        Ok(text)
    }

    /// Read a layout from the text of a TOML file and check it.
    ///
    /// # Errors
    ///
    /// If the text is longer than the most read, does not parse as a
    /// layout, or parses to one [`Self::validate`] refuses.
    pub fn from_toml(text: &str) -> Result<Self> {
        ensure!(
            text.len() <= MAX_FILE_BYTES,
            "the layout file is {} bytes; the most read is {MAX_FILE_BYTES}",
            text.len()
        );
        // The parser's full report quotes the line it choked on, which
        // may be huge. Its message alone gives the reason.
        let layout: Self = toml::from_str(text).map_err(|e| {
            let reason: String = e.message().chars().take(300).collect();
            anyhow::anyhow!("the layout file does not parse: {reason}")
        })?;
        layout.validate()?;
        Ok(layout)
    }
}

impl MuxState {
    /// A picture of the tabs as they stand. `None` when there are no
    /// tabs: there is nothing to come back to.
    #[must_use]
    pub fn layout(&self) -> Option<Layout> {
        // A page is not part of what comes back at the next launch:
        // only tabs with shells are in the picture.
        //
        // A page is a whole tab and never one side of a split. Were
        // one found inside a tab's panes, that tab has no true
        // picture: it is left out, and said so, sooner than written
        // down wrong.
        let (shells, tabs): (Vec<usize>, Vec<TabLayout>) = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.page().is_none())
            .filter_map(|(index, tab)| Some((index, TabLayout::of(tab)?)))
            .unzip();
        if tabs.is_empty() {
            return None;
        }
        // The tab in front, counted among the tabs with shells; with a
        // page in front, the shell the page was opened from.
        let front = self.front_shell_tab();
        let current_tab = shells
            .iter()
            .position(|index| Some(*index) == front)
            .unwrap_or_else(|| {
                log::error!("the tab in front is not among the tabs with shells");
                0
            });
        let groups = groups::written(self, &shells);
        Some(Layout {
            version: if groups.is_some() {
                GROUPS_VERSION
            } else {
                LAYOUT_VERSION
            },
            current_tab,
            groups,
            tabs,
        })
    }

    /// Build the tabs `layout` describes, asking `make` for what each
    /// pane starts with, given the folder its shell was in. Only for a
    /// mux with no tabs yet.
    ///
    /// A folder may have gone since the picture was taken, or may
    /// refuse the shell. One such folder must not cost every tab: a
    /// pane that will not start in its folder is asked for again with
    /// none (`make(None)`), and the number of panes that started that
    /// way is returned for the caller to report.
    ///
    /// Otherwise all or nothing: if the layout is bad, or a shell will
    /// not start even with no folder, the shells started so far are
    /// dropped, the mux is left as it was, and the error says which
    /// pane failed.
    ///
    /// Panes have no size until the caller lays the tabs out.
    ///
    /// # Errors
    ///
    /// If the mux already has tabs, if [`Layout::validate`] refuses
    /// `layout`, or if a pane will not start even with no folder.
    pub fn restore(
        &mut self,
        layout: &Layout,
        mut make: impl FnMut(Option<&Path>) -> NewPane,
    ) -> Result<usize> {
        ensure!(
            self.tabs.is_empty(),
            "a layout can only be restored into a mux with no tabs"
        );
        layout.validate()?;
        // Build aside, so a failure part-way leaves nothing behind.
        // Ids are handed out as panes start; they are only kept if
        // every tab is built.
        let (pane_ids, tab_ids) = (self.next_pane_id, self.next_tab_id);
        let mut moved = 0;
        match self.build_tabs(layout, &mut make, &mut moved) {
            Ok((tabs, groups)) => {
                self.tabs = tabs;
                self.current_tab = layout.current_tab;
                self.set_groups(groups);
                Ok(moved)
            }
            Err(e) => {
                self.next_pane_id = pane_ids;
                self.next_tab_id = tab_ids;
                Err(e)
            }
        }
    }

    /// Every tab `layout` describes, and the groups they are in.
    fn build_tabs(
        &mut self,
        layout: &Layout,
        make: &mut impl FnMut(Option<&Path>) -> NewPane,
        moved: &mut usize,
    ) -> Result<(Vec<Tab>, Vec<Group>)> {
        let mut tabs = Vec::with_capacity(layout.tabs.len());
        for (index, tab) in layout.tabs.iter().enumerate() {
            let tab = self
                .build_tab(tab, make, moved)
                .with_context(|| format!("could not restore tab {index}"))?;
            tabs.push(tab);
        }
        let groups = layout.groups_over(&tabs)?;
        Ok((tabs, groups))
    }

    fn build_tab(
        &mut self,
        layout: &TabLayout,
        make: &mut impl FnMut(Option<&Path>) -> NewPane,
        moved: &mut usize,
    ) -> Result<Tab> {
        let mut ids = Vec::new();
        let root = self.build_node(&layout.root, make, &mut ids, moved)?;
        // `validate` checked the number against the pane count.
        let focus = ids
            .get(layout.focus)
            .copied()
            .with_context(|| format!("pane {} is not in the tab that was built", layout.focus))?;
        let tab = Tab {
            id: self.next_tab_id,
            name: layout.name.clone(),
            focus,
            root,
            attention: None,
            zoomed: layout.zoomed.then_some(focus),
            shell_under: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
            gutter: crate::split_gutter(1.0),
        };
        self.next_tab_id += 1;
        Ok(tab)
    }

    fn build_node(
        &mut self,
        layout: &NodeLayout,
        make: &mut impl FnMut(Option<&Path>) -> NewPane,
        ids: &mut Vec<PaneId>,
        moved: &mut usize,
    ) -> Result<PaneNode> {
        match layout {
            NodeLayout::Pane { cwd } => {
                let pane: Pane = match (self.spawn_pane(make(cwd.as_deref())), cwd) {
                    (Ok(pane), _) => Ok(pane),
                    #[expect(
                        clippy::unnecessary_debug_formatting,
                        reason = "the folder came from terminal output; the debug form escapes bytes unfit for a log"
                    )]
                    (Err(e), Some(folder)) => {
                        // Debug form: the folder came from terminal
                        // output and may hold bytes unfit for a log.
                        log::warn!("pane would not start in {folder:?}: {e:#}");
                        *moved += 1;
                        self.spawn_pane(make(None))
                    }
                    (Err(e), None) => Err(e),
                }
                .with_context(|| format!("pane {} did not start", ids.len()))?;
                ids.push(pane.id);
                Ok(PaneNode::Leaf(Box::new(pane)))
            }
            NodeLayout::Split {
                axis,
                ratio,
                first,
                second,
            } => Ok(PaneNode::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(self.build_node(first, make, ids, moved)?),
                second: Box::new(self.build_node(second, make, ids, moved)?),
            }),
        }
    }
}

#[cfg(test)]
mod tests;
