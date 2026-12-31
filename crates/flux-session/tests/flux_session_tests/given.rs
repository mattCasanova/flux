use std::path::PathBuf;

use flux_mux::{Axis, Layout, NodeLayout, TabLayout};

pub(crate) const HOME: &str = "/Users/someone";
pub(crate) const WORK: &str = "/Users/someone/my work";

pub(crate) fn pane(folder: &str) -> NodeLayout {
    NodeLayout::Pane {
        folder: Some(PathBuf::from(folder)),
    }
}

pub(crate) fn split(axis: Axis, ratio: f32, first: NodeLayout, second: NodeLayout) -> NodeLayout {
    NodeLayout::Split {
        axis,
        ratio,
        first: Box::new(first),
        second: Box::new(second),
    }
}

pub(crate) fn one_tab(root: NodeLayout) -> Layout {
    Layout {
        current: 0,
        tabs: vec![TabLayout { focus: 0, root }],
    }
}

// Three tabs: one pane; a pane beside two, the lower of them with the
// focus; and one pane with no folder, in front. One share is a number
// no file's decimals hold exactly.
pub(crate) fn three_tabs() -> Layout {
    let shared = split(
        Axis::Across,
        0.3,
        pane(HOME),
        split(Axis::Down, 0.75, pane(WORK), pane("/tmp")),
    );
    Layout {
        current: 2,
        tabs: vec![
            TabLayout {
                focus: 0,
                root: pane(HOME),
            },
            TabLayout {
                focus: 2,
                root: shared,
            },
            TabLayout {
                focus: 0,
                root: NodeLayout::Pane { folder: None },
            },
        ],
    }
}
