//! Every change to the list of tabs, the tab in front or the groups
//! runs the check: made on broken groups, each logs why they do not
//! hold, and made on whole groups, logs nothing. `CHANGES` is the
//! list of those changes, and the check's doc points here; a public
//! `&mut self` method on the mux that is in neither list fails a test.

use std::path::Path;

use flux_testlog::{at, logged};
use log::Level;

use super::super::support::{mux_with_tabs, seed};
use super::grouped;
use crate::{Layout, MuxState, Page};

/// One change by its method's name, the mux it starts from, and a
/// call that makes it; the call's answer is whether it did.
type Change = (&'static str, Start, fn(&mut MuxState) -> bool);

/// What a change starts from, whole, and how it is broken.
#[derive(Clone, Copy)]
enum Start {
    /// Groups of 1, 2 and 2 shells, the last in front; broken, group
    /// 0's front is a tab that is not there. No change below touches
    /// group 0.
    Grouped,
    /// No tab at all, as a restore needs; broken, a shell is
    /// remembered behind a page that is not there.
    Empty,
}

impl Start {
    fn whole(self) -> MuxState {
        match self {
            Self::Grouped => grouped(&[1, 2, 2]),
            Self::Empty => mux_with_tabs(0),
        }
    }

    fn broken(self) -> MuxState {
        let mut mux = self.whole();
        match self {
            Self::Grouped => mux.force_group(0, 1, 99),
            Self::Empty => mux.force_behind(Some(99)),
        }
        mux
    }

    /// The line the check logs for the broken mux.
    const fn says(self) -> &'static str {
        match self {
            Self::Grouped => {
                "the tab groups do not hold: group 0's front, tab 99, is not one of its tabs 0..1"
            }
            Self::Empty => {
                "the tab groups do not hold: tab 99 is remembered behind a page, and no page is in front"
            }
        }
    }
}

/// Every change that must end by running the check. A new one goes
/// here.
fn changes() -> [Change; 11] {
    [
        ("create_tab", Start::Grouped, |mux| {
            mux.create_tab(seed(0, 80, 24)).is_ok()
        }),
        ("create_group", Start::Grouped, |mux| {
            mux.create_group(seed(0, 80, 24)).is_ok()
        }),
        ("open_page", Start::Grouped, |mux| {
            mux.open_page(Page::Settings);
            mux.current_tab == 5
        }),
        ("select_tab", Start::Grouped, |mux| mux.select_tab(3)),
        ("select_group", Start::Grouped, |mux| mux.select_group(1)),
        ("cycle_group", Start::Grouped, |mux| mux.cycle_group(-1)),
        ("cycle_tab", Start::Grouped, |mux| mux.cycle_tab(1)),
        ("close_tab", Start::Grouped, |mux| {
            !mux.close_tab(3) && mux.tabs.len() == 4
        }),
        ("move_tab", Start::Grouped, |mux| mux.move_tab(-1)),
        ("name_group", Start::Grouped, |mux| {
            mux.name_group(1, Some("web".into()))
        }),
        ("restore", Start::Empty, |mux| {
            let text = "version = 1\ncurrent_tab = 0\n\n[[tabs]]\nfocus = 0\n\n[tabs.root]\nkind = \"pane\"\n";
            let layout = Layout::from_toml(text).unwrap();
            mux.restore(&layout, |_| seed(0, 80, 24)).is_ok()
        }),
    ]
}

/// The public changes that leave the list of tabs, the tab in front
/// and the groups as they were: inside a tab (its panes, focus, zoom,
/// activity, name), or to the domains. They do not run the check.
const INSIDE_A_TAB: [&str; 15] = [
    "add_domain",
    "all_panes_mut",
    "close_focused_pane",
    "close_surface",
    "focus_leaf",
    "focused_pane_mut",
    "focused_tab_mut",
    "name_tab",
    "note_bell",
    "open_surface_at_edge",
    "open_surface_beside",
    "remove_pane_anywhere",
    "split_focused",
    "split_pane",
    "track_activity",
];

#[test]
fn every_change_runs_the_check() {
    for (name, start, change) in changes() {
        let mut mux = start.broken();
        let (changed, log) = logged(|| change(&mut mux));
        assert!(changed, "{name} made no change");
        assert!(
            at(&log, Level::Error).contains(&start.says()),
            "{name} did not say the groups are broken: {log:?}"
        );

        let mut mux = start.whole();
        let (changed, log) = logged(|| change(&mut mux));
        assert!(changed, "{name} made no change");
        assert_eq!(at(&log, Level::Error), [""; 0], "{name}");
    }
}

/// A public `&mut self` method on the mux is either a change the
/// check runs after, or one inside a tab: never in neither list.
#[test]
fn every_public_change_is_listed() {
    let mut found = Vec::new();
    public_changes(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.sort();
    let mut listed: Vec<String> = changes()
        .iter()
        .map(|(name, ..)| *name)
        .chain(INSIDE_A_TAB)
        .map(str::to_owned)
        .collect();
    listed.sort();
    assert_eq!(found, listed);
}

/// The names of the public `&mut self` methods in every `impl
/// MuxState` under `folder`, the tests left out.
fn public_changes(folder: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                public_changes(&path, found);
            }
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for block in text.split("\nimpl MuxState {\n").skip(1) {
            let block = block.split("\n}\n").next().unwrap();
            for method in block
                .replace("pub const fn ", "pub fn ")
                .split("pub fn ")
                .skip(1)
            {
                let name = method.split(|c: char| !c.is_alphanumeric() && c != '_');
                let params = method.split_once('(').unwrap().1.split_once(')').unwrap().0;
                if params.contains("&mut self") {
                    found.push(name.into_iter().next().unwrap().to_owned());
                }
            }
        }
    }
}
