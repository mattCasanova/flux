//! Tests of saving the tabs as a layout and restoring them.

use super::*;
use std::sync::{Arc, Mutex};

use flux_input::InputEditor;
use flux_terminal::pty::{PtyEvent, WakeCallback};
use flux_terminal::state::TerminalState;
use flux_terminal::{Domain, DomainId, Pty, SpawnSpec};
use flux_types::ResolvedTheme;

mod size;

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
        .process_bytes(report.as_bytes(), std::time::Instant::now());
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
        groups: None,
        tabs: vec![
            TabLayout {
                focus: 0,
                zoomed: false,
                name: None,
                root: pane("/a"),
            },
            TabLayout {
                focus: 2,
                zoomed: true,
                name: None,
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
        groups: None,
        tabs: vec![TabLayout {
            focus: 0,
            zoomed: false,
            name: None,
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
            pane.terminal
                .process_bytes(report.as_bytes(), std::time::Instant::now());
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
        name: None,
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
        name: None,
        root: NodeLayout::Pane { cwd: None },
    };
    let mut layout = Layout {
        version: LAYOUT_VERSION,
        current_tab: 0,
        groups: None,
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
/// in tests/pages.rs and the app's harness.)
#[test]
fn pages_are_left_out_of_the_saved_layout() {
    let mut mux = MuxState::new();
    assert!(mux.layout().is_none());
    mux.open_page(crate::Page::Settings);
    assert!(mux.layout().is_none(), "a page alone is nothing to save");
}
