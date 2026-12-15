//! A saveable picture of the tabs: which splits, which pane has
//! focus, and the folder each shell was in. Plain data with no live
//! shell in it, so it can be written to a file and read back.
//!
//! [`MuxState::layout`] takes the picture; [`MuxState::restore`]
//! rebuilds tabs from one, starting a fresh shell for each pane. What
//! a shell was running, and its scrollback, are not kept.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{MuxState, NewPane, Pane, PaneId, PaneNode, SplitAxis, Tab};
use flux_types::Rect;

/// The format written today. A file with any other number is refused:
/// guessing at a newer format could open the wrong thing.
pub const LAYOUT_VERSION: u32 = 1;

/// Most tabs a layout may hold. A file is read from disk and each
/// pane starts a process, so a bad file must not be able to start
/// more than [`MAX_PANES`] of them.
pub const MAX_TABS: usize = 64;
/// Most panes one tab may hold.
pub const MAX_PANES_PER_TAB: usize = 32;
/// Most panes a whole layout may hold.
pub const MAX_PANES: usize = 128;
/// The smallest and largest share a split may give its first child.
/// Outside this a pane is too thin to see or to reach.
pub const RATIO_RANGE: std::ops::RangeInclusive<f32> = 0.05..=0.95;
/// Largest layout file read, in bytes. A real one is a few kilobytes.
pub const MAX_FILE_BYTES: usize = 1024 * 1024;

/// Every tab, and which one was on screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// The format's number: [`LAYOUT_VERSION`] when written, and the
    /// only one read.
    pub version: u32,
    /// Index into `tabs` of the tab on screen.
    pub current_tab: usize,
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
    /// The picture of `node`. `None` if a page is anywhere in it: a
    /// page is not part of a saved layout, and there is no pane to
    /// write in its place.
    fn of(node: &PaneNode) -> Option<Self> {
        match node {
            PaneNode::Leaf(pane) => Some(Self::Pane {
                cwd: pane.folder().map(Path::to_path_buf),
            }),
            PaneNode::Split {
                axis,
                ratio,
                first,
                second,
            } => Some(Self::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(Self::of(first)?),
                second: Box::new(Self::of(second)?),
            }),
            PaneNode::Page(_) => None,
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

impl Layout {
    /// Check that the picture describes something that can be built.
    /// Everything [`MuxState::restore`] relies on is checked here, so
    /// that it never has to guess.
    ///
    /// # Errors
    ///
    /// If the version is not the one this Flux reads; if there are no
    /// tabs, or more tabs or panes than the limits; if the current
    /// tab or a tab's focus names something that is not there; if a
    /// tab with one pane is zoomed; or if a split's ratio is out of
    /// range. The error says which.
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == LAYOUT_VERSION,
            "layout version {} is not one this Flux reads (it reads {LAYOUT_VERSION})",
            self.version
        );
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
        }
        Ok(())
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
            .filter_map(|(index, tab)| {
                let Some(root) = NodeLayout::of(&tab.root) else {
                    log::error!(
                        "tab {} has a page among its panes; it is left out of the saved layout",
                        tab.id
                    );
                    return None;
                };
                let ids = tab.root.ids();
                let number = |id: PaneId| ids.iter().position(|other| *other == id);
                let tab = TabLayout {
                    // A tab's focus is always one of its panes; were it
                    // not, say so and fall back to the first, which is
                    // at least a pane that exists.
                    focus: number(tab.focus).unwrap_or_else(|| {
                        log::error!("tab {} focuses a pane it does not hold", tab.id);
                        debug_assert!(false, "tab focus outside its tree");
                        0
                    }),
                    zoomed: tab.is_zoomed(),
                    root,
                };
                Some((index, tab))
            })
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
        Some(Layout {
            version: LAYOUT_VERSION,
            current_tab,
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
        let mut tabs = Vec::with_capacity(layout.tabs.len());
        let mut moved = 0;
        for (index, tab) in layout.tabs.iter().enumerate() {
            match self.build_tab(tab, &mut make, &mut moved) {
                Ok(tab) => tabs.push(tab),
                Err(e) => {
                    self.next_pane_id = pane_ids;
                    self.next_tab_id = tab_ids;
                    return Err(e.context(format!("could not restore tab {index}")));
                }
            }
        }
        self.tabs = tabs;
        self.current_tab = layout.current_tab;
        Ok(moved)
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
            focus,
            root,
            attention: None,
            zoomed: layout.zoomed.then_some(focus),
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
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
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use flux_input::InputEditor;
    use flux_terminal::pty::{PtyEvent, WakeCallback};
    use flux_terminal::state::TerminalState;
    use flux_terminal::{Domain, DomainId, Pty, SpawnSpec};
    use flux_types::ResolvedTheme;

    /// A fake shell that counts itself gone when dropped.
    struct NoShell(Arc<Mutex<usize>>);
    impl Drop for NoShell {
        fn drop(&mut self) {
            *self.0.lock().unwrap() += 1;
        }
    }
    impl Pty for NoShell {
        fn write(&mut self, _data: &[u8]) -> Result<()> {
            Ok(())
        }
        fn read_events(&self) -> Vec<PtyEvent> {
            Vec::new()
        }
        fn resize(&mut self, _cols: u16, _rows: u16) -> Result<()> {
            Ok(())
        }
    }

    /// Starts fake shells, noting the folder each was asked for, and
    /// refuses the spawn numbered `fail_at` (counting from 0).
    #[derive(Default)]
    struct Shells {
        folders: Arc<Mutex<Vec<Option<PathBuf>>>>,
        fail_at: Option<usize>,
        /// A folder no shell may start in.
        closed: Option<PathBuf>,
        /// How many of its shells have been dropped.
        dropped: Arc<Mutex<usize>>,
    }
    impl Domain for Shells {
        fn spawn_pane(
            &self,
            spec: &SpawnSpec,
            _cols: u16,
            _rows: u16,
            _wake: WakeCallback,
        ) -> Result<Box<dyn Pty + Send>> {
            let mut folders = self.folders.lock().unwrap();
            if self.fail_at == Some(folders.len()) {
                anyhow::bail!("no more shells");
            }
            if spec.cwd.is_some() && spec.cwd == self.closed {
                anyhow::bail!("that folder is closed");
            }
            folders.push(spec.cwd.clone());
            drop(folders);
            Ok(Box::new(NoShell(self.dropped.clone())))
        }
        fn id(&self) -> DomainId {
            0
        }
        fn name(&self) -> &'static str {
            "test"
        }
    }

    fn mux(shells: Shells) -> MuxState {
        let mut mux = MuxState::new();
        mux.add_domain(Box::new(shells));
        mux
    }

    fn seed(cwd: Option<&Path>) -> NewPane {
        NewPane {
            domain_id: 0,
            spec: SpawnSpec {
                cwd: cwd.map(Path::to_path_buf),
                ..SpawnSpec::default()
            },
            cols: 80,
            rows: 24,
            wake: Box::new(|| {}),
            terminal: TerminalState::new(80, 24, 100, ResolvedTheme::default()),
            input: InputEditor::new(),
        }
    }

    /// The focused pane's shell reports that it is in `folder` (OSC 7).
    fn cd(mux: &mut MuxState, folder: &str) {
        let report = format!("\x1b]7;file://localhost{folder}\x1b\\");
        mux.focused_pane_mut()
            .unwrap()
            .terminal
            .process_bytes(report.as_bytes());
    }

    /// Two tabs. The first is one pane in `/a`. The second is
    /// `/b | (/c over /d)`, zoomed on `/d`, and on screen.
    fn busy_mux() -> MuxState {
        let mut mux = mux(Shells::default());
        mux.create_tab(seed(None)).unwrap();
        cd(&mut mux, "/a");
        mux.create_tab(seed(None)).unwrap();
        cd(&mut mux, "/b");
        mux.split_focused(SplitAxis::Horizontal, seed(None))
            .unwrap();
        cd(&mut mux, "/c");
        mux.split_focused(SplitAxis::Vertical, seed(None)).unwrap();
        cd(&mut mux, "/d");
        mux.focused_tab_mut().unwrap().toggle_zoom();
        mux
    }

    fn pane(cwd: &str) -> NodeLayout {
        NodeLayout::Pane {
            cwd: Some(cwd.into()),
        }
    }

    fn busy_layout() -> Layout {
        Layout {
            version: LAYOUT_VERSION,
            current_tab: 1,
            tabs: vec![
                TabLayout {
                    focus: 0,
                    zoomed: false,
                    root: pane("/a"),
                },
                TabLayout {
                    focus: 2,
                    zoomed: true,
                    root: NodeLayout::Split {
                        axis: SplitAxis::Horizontal,
                        ratio: 0.5,
                        first: Box::new(pane("/b")),
                        second: Box::new(NodeLayout::Split {
                            axis: SplitAxis::Vertical,
                            ratio: 0.5,
                            first: Box::new(pane("/c")),
                            second: Box::new(pane("/d")),
                        }),
                    },
                },
            ],
        }
    }

    #[test]
    fn the_picture_holds_splits_focus_zoom_and_folders() {
        assert_eq!(busy_mux().layout(), Some(busy_layout()));
    }

    #[test]
    fn no_tabs_means_no_picture() {
        assert_eq!(mux(Shells::default()).layout(), None);
    }

    /// Written to text and read back, a layout is unchanged.
    #[test]
    fn a_layout_survives_the_trip_through_a_file() {
        let text = busy_layout().to_toml().unwrap();
        assert_eq!(Layout::from_toml(&text).unwrap(), busy_layout(), "{text}");
    }

    /// The file format, pinned: a change here is a change to what
    /// older and newer copies of Flux can read from each other.
    #[test]
    fn the_file_format_is_what_it_was() {
        let text = "\
version = 1
current_tab = 1

[[tabs]]
focus = 0

[tabs.root]
kind = \"pane\"
cwd = \"/a\"

[[tabs]]
focus = 2
zoomed = true

[tabs.root]
kind = \"split\"
axis = \"horizontal\"
ratio = 0.5

[tabs.root.first]
kind = \"pane\"
cwd = \"/b\"

[tabs.root.second]
kind = \"split\"
axis = \"vertical\"
ratio = 0.5

[tabs.root.second.first]
kind = \"pane\"
cwd = \"/c\"

[tabs.root.second.second]
kind = \"pane\"
cwd = \"/d\"
";
        assert_eq!(busy_layout().to_toml().unwrap(), text);
        assert_eq!(Layout::from_toml(text).unwrap(), busy_layout());

        // A pane whose shell never said where it was has no `cwd` line.
        let bare = Layout {
            version: LAYOUT_VERSION,
            current_tab: 0,
            tabs: vec![TabLayout {
                focus: 0,
                zoomed: false,
                root: NodeLayout::Pane { cwd: None },
            }],
        };
        let text =
            "version = 1\ncurrent_tab = 0\n\n[[tabs]]\nfocus = 0\n\n[tabs.root]\nkind = \"pane\"\n";
        assert_eq!(bare.to_toml().unwrap(), text);
        assert_eq!(Layout::from_toml(text).unwrap(), bare);
    }

    /// Restoring builds the same tabs, each shell asked to start in
    /// the folder the old one was in.
    #[test]
    fn restore_rebuilds_the_tabs_in_their_folders() {
        let folders = Arc::new(Mutex::new(Vec::new()));
        let mut mux = mux(Shells {
            folders: folders.clone(),
            ..Shells::default()
        });
        assert_eq!(mux.restore(&busy_layout(), seed).unwrap(), 0);

        let asked: Vec<Option<PathBuf>> = ["/a", "/b", "/c", "/d"]
            .iter()
            .map(|folder| Some(PathBuf::from(folder)))
            .collect();
        assert_eq!(*folders.lock().unwrap(), asked);

        // The new shells have not reported a folder yet; once they
        // do, the picture is the one that was restored.
        assert_eq!(mux.current_tab, 1);
        for (tab, folder) in [(0, vec!["/a"]), (1, vec!["/b", "/c", "/d"])] {
            for (pane, folder) in mux.tabs[tab].root.panes_mut().into_iter().zip(folder) {
                let report = format!("\x1b]7;file://localhost{folder}\x1b\\");
                pane.terminal.process_bytes(report.as_bytes());
            }
        }
        assert_eq!(mux.layout(), Some(busy_layout()));
        assert!(mux.tabs[1].is_zoomed());
        assert_eq!(mux.tabs[1].visible_panes().len(), 1);

        // Ids are distinct across the whole mux.
        let mut ids: Vec<PaneId> = mux.tabs.iter().flat_map(|tab| tab.root.ids()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4);
        assert_ne!(mux.tabs[0].id, mux.tabs[1].id);
    }

    /// A pane whose folder refuses the shell starts with no folder;
    /// the rest of the session is untouched, and the caller is told
    /// how many panes moved.
    #[test]
    fn one_closed_folder_costs_one_pane_its_folder() {
        let folders = Arc::new(Mutex::new(Vec::new()));
        let mut mux = mux(Shells {
            folders: folders.clone(),
            closed: Some("/c".into()),
            ..Shells::default()
        });
        assert_eq!(mux.restore(&busy_layout(), seed).unwrap(), 1);
        let started: Vec<Option<PathBuf>> = vec![
            Some("/a".into()),
            Some("/b".into()),
            None,
            Some("/d".into()),
        ];
        assert_eq!(*folders.lock().unwrap(), started);
        assert_eq!(mux.tabs.len(), 2);
        assert_eq!(mux.tabs[1].root.ids().len(), 3);
    }

    /// A shell that will not start undoes the whole restore: the
    /// shells already started are dropped and the id counters go back
    /// to where they stood.
    #[test]
    fn a_failed_restore_leaves_nothing_behind() {
        let dropped = Arc::new(Mutex::new(0));
        // Spawn 0 is a tab opened and closed first, so the counters
        // do not start at zero; the restore's third spawn then fails.
        let mut mux = mux(Shells {
            fail_at: Some(3),
            dropped: dropped.clone(),
            ..Shells::default()
        });
        mux.create_tab(seed(None)).unwrap();
        mux.close_tab(0);
        assert_eq!(*dropped.lock().unwrap(), 1);
        let before = (mux.next_pane_id, mux.next_tab_id);
        assert_eq!(before, (1, 1));

        let error = mux.restore(&busy_layout(), seed).unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("tab 1"), "{error}");
        assert!(error.contains("pane 1"), "{error}");
        assert!(error.contains("no more shells"), "{error}");
        assert!(mux.tabs.is_empty());
        assert_eq!((mux.next_pane_id, mux.next_tab_id), before);
        assert_eq!(*dropped.lock().unwrap(), 3, "both started shells are gone");
    }

    #[test]
    fn restore_is_only_for_an_empty_mux() {
        let mut mux = busy_mux();
        let error = mux.restore(&busy_layout(), seed).unwrap_err();
        assert!(format!("{error:#}").contains("no tabs"), "{error:#}");
        assert_eq!(mux.tabs.len(), 2, "untouched");
    }

    /// Each way a layout can be wrong is named, and starts no shell.
    #[test]
    fn a_bad_layout_is_refused_with_the_reason() {
        fn split(layout: &mut Layout) -> &mut f32 {
            match &mut layout.tabs[1].root {
                NodeLayout::Split { ratio, .. } => ratio,
                NodeLayout::Pane { .. } => panic!("tab 1 is a split"),
            }
        }
        let bad = |change: fn(&mut Layout), reason: &str| {
            let mut layout = busy_layout();
            change(&mut layout);
            let folders = Arc::new(Mutex::new(Vec::new()));
            let mut mux = mux(Shells {
                folders: folders.clone(),
                ..Shells::default()
            });
            let error = format!("{:#}", mux.restore(&layout, seed).unwrap_err());
            assert!(error.contains(reason), "wanted {reason:?} in {error:?}");
            assert!(folders.lock().unwrap().is_empty(), "a shell was started");
        };
        bad(|l| l.version = 2, "version 2");
        bad(|l| l.tabs.clear(), "no tabs");
        bad(|l| l.current_tab = 2, "shows tab 2");
        bad(|l| l.tabs[1].focus = 3, "focuses pane 3");
        bad(|l| l.tabs[0].zoomed = true, "zoomed but has only one pane");
        bad(|l| *split(l) = 0.0, "ratio is 0");
        bad(|l| *split(l) = 1.0, "ratio is 1");
        bad(|l| *split(l) = 0.04, "ratio is 0.04");
        bad(|l| *split(l) = 0.96, "ratio is 0.96");
        bad(|l| *split(l) = -0.5, "ratio is -0.5");
        bad(|l| *split(l) = f32::INFINITY, "ratio is inf");
        bad(|l| *split(l) = f32::NAN, "ratio is NaN");
        bad(
            |l| {
                // Five tabs of 32 panes: each within its own limit.
                l.tabs = vec![full_tab(); 5];
                l.current_tab = 0;
            },
            "160 panes in all",
        );
        bad(
            |l| {
                let tab = l.tabs[0].clone();
                l.tabs = vec![tab; MAX_TABS + 1];
            },
            "65 tabs",
        );
        bad(
            |l| {
                l.tabs[0].root = NodeLayout::Split {
                    axis: SplitAxis::Vertical,
                    ratio: 0.5,
                    first: Box::new(full_tab().root),
                    second: Box::new(NodeLayout::Pane { cwd: None }),
                };
            },
            "33 panes",
        );
    }

    /// A tab holding exactly the most panes one tab may.
    fn full_tab() -> TabLayout {
        let mut root = NodeLayout::Pane { cwd: None };
        for _ in 1..MAX_PANES_PER_TAB {
            root = NodeLayout::Split {
                axis: SplitAxis::Vertical,
                ratio: 0.5,
                first: Box::new(root),
                second: Box::new(NodeLayout::Pane { cwd: None }),
            };
        }
        TabLayout {
            focus: 0,
            zoomed: false,
            root,
        }
    }

    /// The limits themselves are allowed; one more is not. And what
    /// cannot be read back is refused at save time.
    #[test]
    fn the_limits_are_inclusive_and_hold_at_save_time() {
        let one = TabLayout {
            focus: 0,
            zoomed: false,
            root: NodeLayout::Pane { cwd: None },
        };
        let mut layout = Layout {
            version: LAYOUT_VERSION,
            current_tab: 0,
            tabs: vec![one.clone(); MAX_TABS],
        };
        layout.validate().expect("64 tabs are allowed");
        layout.tabs = vec![full_tab(); MAX_PANES / MAX_PANES_PER_TAB];
        layout
            .validate()
            .expect("128 panes, 32 to a tab, are allowed");
        let text = layout.to_toml().expect("and can be saved");
        assert_eq!(Layout::from_toml(&text).unwrap(), layout);

        layout.tabs.push(one);
        let error = format!("{:#}", layout.to_toml().unwrap_err());
        assert!(error.contains("cannot be saved"), "{error}");
        assert!(error.contains("129 panes in all"), "{error}");
    }

    #[test]
    fn a_huge_or_garbled_file_is_refused_briefly() {
        let huge = "#".repeat(MAX_FILE_BYTES + 1);
        let error = format!("{:#}", Layout::from_toml(&huge).unwrap_err());
        assert!(error.contains("bytes"), "{error}");

        let long_line = format!("version = {}", "9".repeat(100_000));
        let error = format!("{:#}", Layout::from_toml(&long_line).unwrap_err());
        assert!(error.contains("does not parse"), "{error}");
        assert!(error.contains("number"), "the reason is kept: {error}");
        assert!(error.len() < 400, "{} bytes of error", error.len());

        // A shell that reports an absurd folder cannot make a file
        // that will not load.
        let mut layout = busy_layout();
        layout.tabs[0].root = NodeLayout::Pane {
            cwd: Some(format!("/{}", "a".repeat(MAX_FILE_BYTES)).into()),
        };
        let error = format!("{:#}", layout.to_toml().unwrap_err());
        assert!(error.contains("cannot be saved"), "{error}");
    }

    #[test]
    fn a_file_that_is_not_a_layout_is_an_error() {
        for (text, reason) in [
            ("not toml at all [", "does not parse"),
            ("version = 1\ncurrent_tab = 0\ntabs = []\n", "no tabs"),
            (
                "version = 1\ncurrent_tab = 0\nsurprise = true\n[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"pane\"\n",
                "does not parse",
            ),
            (
                "version = 1\ncurrent_tab = 0\n[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"window\"\n",
                "does not parse",
            ),
        ] {
            let error = format!("{:#}", Layout::from_toml(text).unwrap_err());
            assert!(error.contains(reason), "wanted {reason:?} in {error:?}");
        }
    }

    /// A page alone is nothing to save. (That a page among shells is
    /// left out, and which shell is then called current, is tested
    /// where shells can be made: `a_page_remembers_the_shell_behind_it`
    /// in lib.rs and the app's harness.)
    #[test]
    fn pages_are_left_out_of_the_saved_layout() {
        let mut mux = MuxState::new();
        assert!(mux.layout().is_none());
        mux.open_page(crate::Page::Settings);
        assert!(mux.layout().is_none(), "a page alone is nothing to save");
    }
}
