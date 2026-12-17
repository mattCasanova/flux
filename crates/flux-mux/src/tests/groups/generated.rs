//! The check holds after every step of long generated runs of every
//! change there is: new tabs and groups, a close at any place, moves,
//! the page opened and closed, every way of choosing a tab, names, and
//! the trip through the saved file. Each kind of step is counted, and
//! held to a floor, so the runs cannot pass by doing nothing.

use super::super::support::{mux_with_tabs, seed};
use crate::{Layout, MuxState, Page};

/// A small generator of its own (xorshift): the same numbers on every
/// run, so a failure can be run again.
struct Dice(u64);

impl Dice {
    /// A number below `n`, which is not 0.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n).unwrap()).unwrap()
    }

    /// Forward or back.
    fn step(&mut self) -> i32 {
        if self.below(2) == 0 { 1 } else { -1 }
    }
}

/// One change, picked by `dice`; what it was, for a failure's report.
fn one_step(mux: &mut MuxState, dice: &mut Dice) -> String {
    let (tabs, groups) = (mux.tabs.len(), mux.groups().len());
    match dice.below(16) {
        0..=2 => format!("new tab: {}", mux.create_tab(seed(0, 80, 24)).is_ok()),
        3 => format!("new group: {}", mux.create_group(seed(0, 80, 24)).is_ok()),
        4 | 5 => {
            let at = dice.below(tabs + 1);
            format!("close {at}: {}", mux.close_tab(at))
        }
        6 => format!("move: {}", mux.move_tab(dice.step())),
        7 => {
            mux.open_page(Page::Settings);
            "open the page".into()
        }
        8 => match mux.tabs.iter().position(|tab| tab.page().is_some()) {
            Some(page) => format!("close the page at {page}: {}", mux.close_tab(page)),
            None => "no page to close".into(),
        },
        9 => {
            let at = dice.below(tabs + 1);
            format!("select {at}: {}", mux.select_tab(at))
        }
        10 => format!("cycle tab: {}", mux.cycle_tab(dice.step())),
        11 => {
            let at = dice.below(groups + 1);
            format!("select group {at}: {}", mux.select_group(at))
        }
        12 => format!("cycle group: {}", mux.cycle_group(dice.step())),
        13 => {
            let at = dice.below(4);
            format!("tab {at} of the group: {}", mux.select_in_group(at))
        }
        14 => {
            let (at, name) = (dice.below(groups + 1), name(dice));
            format!("name {at} {name:?}: {}", mux.name_group(at, name.clone()))
        }
        _ => match restored(mux) {
            Some(fresh) => {
                *mux = fresh;
                "saved and restored".into()
            }
            None => "nothing to save".into(),
        },
    }
}

fn name(dice: &mut Dice) -> Option<String> {
    match dice.below(4) {
        0 => None,
        1 => Some("  ".into()),
        2 => Some("web".into()),
        _ => Some("a long name ".repeat(7)),
    }
}

/// `mux` through the file and into a new mux: the same groups, names,
/// fronts and tab in front come back.
fn restored(mux: &MuxState) -> Option<MuxState> {
    let text = mux.layout()?.to_toml().unwrap();
    let mut fresh = mux_with_tabs(0);
    fresh
        .restore(&Layout::from_toml(&text).unwrap(), |_| seed(0, 80, 24))
        .unwrap();
    let read = |mux: &MuxState| {
        let groups = mux.groups().into_iter();
        let views = groups.map(|group| (group.name.map(str::to_owned), group.tabs, group.front));
        views.collect::<Vec<_>>()
    };
    assert_eq!(read(&fresh), read(mux), "{text}");
    assert_eq!(Some(fresh.current_tab), mux.front_shell_tab(), "{text}");
    Some(fresh)
}

/// What the tabs looked like before or after a step, to tell what it
/// did.
struct Look {
    tabs: usize,
    on_screen: Option<u64>,
    page_in_front: bool,
    has_page: bool,
}

fn look(mux: &MuxState) -> Look {
    let shown = mux.tabs.get(mux.current_tab);
    Look {
        tabs: mux.tabs.len(),
        on_screen: shown.map(|tab| tab.id),
        page_in_front: shown.is_some_and(|tab| tab.page().is_some()),
        has_page: mux.tabs.iter().any(|tab| tab.page().is_some()),
    }
}

/// How many steps of each kind the runs took.
#[derive(Debug, Default)]
struct Kinds {
    pages_opened: usize,
    pages_closed: usize,
    on_screen_closed: usize,
    background_closed: usize,
    moves: usize,
    group_switches: usize,
    onto_the_page: usize,
    restores: usize,
}

impl Kinds {
    fn count(&mut self, what: &str, before: &Look, after: &Look, mux: &MuxState) {
        if what == "saved and restored" {
            self.restores += 1;
            return;
        }
        self.pages_opened += usize::from(!before.has_page && after.has_page);
        self.pages_closed += usize::from(before.has_page && !after.has_page);
        // A shell closed: one tab fewer, and the page still there or
        // not, as before.
        if after.tabs < before.tabs && before.has_page == after.has_page {
            let gone = before
                .on_screen
                .is_some_and(|id| mux.tabs.iter().all(|tab| tab.id != id));
            self.on_screen_closed += usize::from(gone);
            self.background_closed += usize::from(!gone);
        }
        self.moves += usize::from(what == "move: true");
        let switch = what.starts_with("select group") || what.starts_with("cycle group");
        self.group_switches += usize::from(switch && what.ends_with("true"));
        let step = what.starts_with("select ") || what.starts_with("cycle tab");
        self.onto_the_page += usize::from(step && !before.page_in_front && after.page_in_front);
    }
}

#[test]
fn the_check_holds_after_every_generated_step() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let (mut most_groups, mut kinds) = (0, Kinds::default());
    for run in 0..30 {
        let mut mux = mux_with_tabs(0);
        let mut done: Vec<String> = Vec::new();
        for _ in 0..200 {
            let before = look(&mux);
            done.push(one_step(&mut mux, &mut dice));
            if let Err(e) = mux.check_groups() {
                let last: Vec<_> = done.iter().rev().take(6).rev().collect();
                panic!("run {run}, step {}, after {last:?}: {e:#}", done.len());
            }
            most_groups = most_groups.max(mux.groups().len());
            kinds.count(done.last().unwrap(), &before, &look(&mux), &mux);
        }
    }
    // The runs went everywhere they mean to: many groups, and many
    // steps of each kind. About half of what this seed gives.
    assert!(most_groups >= 5, "at most {most_groups} groups");
    let floors = [
        (kinds.pages_opened, 100),
        (kinds.pages_closed, 50),
        (kinds.on_screen_closed, 20),
        (kinds.background_closed, 200),
        (kinds.moves, 100),
        (kinds.group_switches, 200),
        (kinds.onto_the_page, 25),
        (kinds.restores, 100),
    ];
    for (taken, floor) in floors {
        assert!(taken >= floor, "{taken} under {floor}: {kinds:?}");
    }
}
