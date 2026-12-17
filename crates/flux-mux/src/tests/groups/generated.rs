//! The check holds after every step of long generated runs of every
//! change there is: new tabs and groups, a close at any place, moves,
//! the page opened and closed, every way of choosing a tab, and names.

use super::super::support::{mux_with_tabs, seed};
use crate::{MuxState, Page};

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
    match dice.below(15) {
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
        _ => {
            let (at, name) = (dice.below(groups + 1), name(dice));
            format!("name {at} {name:?}: {}", mux.name_group(at, name.clone()))
        }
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

#[test]
fn the_check_holds_after_every_generated_step() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let mut most_groups = 0;
    for run in 0..30 {
        let mut mux = mux_with_tabs(0);
        let mut done: Vec<String> = Vec::new();
        for _ in 0..200 {
            done.push(one_step(&mut mux, &mut dice));
            if let Err(e) = mux.check_groups() {
                let last: Vec<_> = done.iter().rev().take(6).rev().collect();
                panic!("run {run}, step {}, after {last:?}: {e:#}", done.len());
            }
            most_groups = most_groups.max(mux.groups().len());
        }
    }
    // The runs went somewhere: many groups.
    assert!(most_groups >= 5, "at most {most_groups} groups");
}
