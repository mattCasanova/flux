//! What must hold of every tab after every step of the run.

use std::collections::HashSet;

use flux_types::Rect;

use super::{Counts, Run, SLACK};
use crate::Leaf;

/// Whether `a` and `b` share no pixel.
fn apart(a: Rect, b: Rect) -> bool {
    a.x + a.width <= b.x + SLACK
        || b.x + b.width <= a.x + SLACK
        || a.y + a.height <= b.y + SLACK
        || b.y + b.height <= a.y + SLACK
}

/// Whether `r` lies inside `room`.
fn inside(r: Rect, room: Rect) -> bool {
    r.x >= room.x - SLACK
        && r.y >= room.y - SLACK
        && r.x + r.width <= room.x + room.width + SLACK
        && r.y + r.height <= room.y + room.height + SLACK
}

impl Run {
    /// What must hold of every tab after step `n`, `what`.
    pub(super) fn check(&mut self, n: usize, what: &str) {
        let mut ids = HashSet::new();
        for tab in &self.mux.tabs {
            let at = format!("step {n} ({what}), tab {}", tab.id);
            assert!(tab.root.holds(tab.focus), "{at}: the focus is no leaf");
            let zoom = tab.zoomed;
            assert!(zoom.is_none() || zoom == Some(tab.focus), "{at}: {zoom:?}");
            assert!(!tab.root.ids().is_empty(), "{at}: no shell");
            let want = match tab.focused_leaf() {
                Some(Leaf::Surface(_)) => {
                    self.counts.over_surface += 1;
                    self.under.get(&tab.id).copied().flatten()
                }
                Some(Leaf::Shell(_)) | None => Some(tab.focus),
            };
            assert_eq!(tab.shell_in_front().map(|pane| pane.id), want, "{at}");
            let rects: Vec<Rect> = tab.visible_leaves().iter().map(Leaf::viewport).collect();
            assert!(
                rects.iter().all(|r| inside(*r, tab.content)),
                "{at}: {rects:?}"
            );
            for (i, a) in rects.iter().enumerate() {
                assert!(
                    rects[i + 1..].iter().all(|b| apart(*a, *b)),
                    "{at}: {rects:?}"
                );
            }
            assert!(
                !tab.is_zoomed() || rects == [tab.content],
                "{at}: {rects:?}"
            );
            for id in tab.root.leaf_ids() {
                assert!(self.seen.contains(&id) && ids.insert(id), "{at}: id {id}");
            }
        }
    }
}

impl Counts {
    /// Add the counts of one run.
    pub(super) fn add(&mut self, run: &Self) {
        self.over_surface += run.over_surface;
        self.handed_on += run.handed_on;
        self.split_under_zoom += run.split_under_zoom;
        self.emptied += run.emptied;
        self.dragged += run.dragged;
        self.gone_with_surface += run.gone_with_surface;
        self.saved += run.saved;
    }

    /// Whether every count is over its floor, set below what twenty
    /// runs of five hundred steps make.
    pub(super) const fn over_floors(&self) -> bool {
        self.over_surface > FLOORS[0]
            && self.handed_on > FLOORS[1]
            && self.split_under_zoom > FLOORS[2]
            && self.emptied > FLOORS[3]
            && self.dragged > FLOORS[4]
            && self.gone_with_surface > FLOORS[5]
            && self.saved > FLOORS[6]
    }
}

/// The floors, in the order of [`Counts`]' fields, near half of what
/// the run made when they were set: 5047, 46, 14, 183, 325, 119, 658.
const FLOORS: [u32; 7] = [2_500, 20, 6, 90, 150, 50, 300];
