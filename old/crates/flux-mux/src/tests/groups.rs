//! Tab groups: the rules the shape settled, each on the mux direct.
//! A group is a count of shells over the flat list; the tests read
//! it back as the ids of its tabs and of its front.

use super::support::{mux_with_tabs, seed};
use crate::MuxState;

mod check;
mod close;
mod file;
mod generated;
mod held;
mod moving;
mod steps;
mod walk;

/// A mux of shells in groups of `sizes`, each made as a person would:
/// a new group, then new tabs in it. The last tab made is in front.
fn grouped(sizes: &[usize]) -> MuxState {
    let mut mux = mux_with_tabs(0);
    for (number, size) in sizes.iter().enumerate() {
        for n in 0..*size {
            if n == 0 && number > 0 {
                mux.create_group(seed(0, 80, 24)).unwrap();
            } else {
                mux.create_tab(seed(0, 80, 24)).unwrap();
            }
        }
    }
    mux.check_groups().unwrap();
    mux
}

/// Each group as the ids of its tabs and the id of its front.
fn shape(mux: &MuxState) -> Vec<(Vec<u64>, u64)> {
    mux.groups()
        .iter()
        .map(|group| {
            let ids = mux.tabs[group.tabs.clone()].iter().map(|tab| tab.id);
            (ids.collect(), mux.tabs[group.front].id)
        })
        .collect()
}

/// The id of the tab on screen.
fn on_screen(mux: &MuxState) -> u64 {
    mux.tabs[mux.current_tab].id
}
