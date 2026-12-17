//! The steps of the run judged as they are made: a press on a gap, a
//! drag of the divider held (which may be beside a surface closed
//! since), and a save written, read back and restored.

use flux_terminal::PaneId;
use flux_types::{Point, Rect, num};

use super::{ROOM, Run};
use crate::layout::RATIO_RANGE;
use crate::tests::dividers::ratios;
use crate::tests::support::{counted_mux, seed};
use crate::{Divider, DividerMove, Layout, Leaf, PaneFloor, PaneNode, SplitAxis};

/// The floor the drags are made with.
const FLOOR: PaneFloor = PaneFloor {
    width: 50.0,
    height: 30.0,
};

/// A leaf that names a gap, and whether it is a surface.
type Name = (PaneId, bool);

/// A gap of a tab: its split's axis, the leaves that name it (the last
/// of the first side and the first of the second), and its middle, as
/// last laid out.
struct Gap {
    axis: SplitAxis,
    names: [Name; 2],
    at: Point,
}

/// The divider held: the tab it is in (by id), the leaves that name
/// it, and the tab's leaves at the press.
pub(super) struct Hold {
    tab: u64,
    divider: Divider,
    names: [Name; 2],
    leaves: Vec<PaneId>,
}

/// The rect that holds every leaf of `side`, as last laid out.
fn bounds(side: &PaneNode) -> Rect {
    let rects: Vec<Rect> = side.leaves().iter().map(Leaf::viewport).collect();
    let low = |edge: fn(&Rect) -> f32| rects.iter().map(edge).fold(f32::INFINITY, f32::min);
    let high = |edge: fn(&Rect) -> f32| rects.iter().map(edge).fold(f32::NEG_INFINITY, f32::max);
    let (left, top) = (low(|r| r.x), low(|r| r.y));
    let (right, bottom) = (high(|r| r.x + r.width), high(|r| r.y + r.height));
    Rect::new(left, top, right - left, bottom - top)
}

/// The name `leaf`, at one end of a side, gives a gap.
fn named(leaf: Option<&Leaf<'_>>) -> Name {
    let leaf = leaf.expect("a side holds a leaf");
    (leaf.id(), matches!(leaf, Leaf::Surface(_)))
}

/// Every gap of `node`, outer first.
fn gaps(node: &PaneNode, out: &mut Vec<Gap>) {
    if let PaneNode::Split {
        axis,
        first,
        second,
        ..
    } = node
    {
        let (a, b) = (bounds(first), bounds(second));
        let at = match axis {
            SplitAxis::Horizontal => Point::new((a.x + a.width + b.x) / 2.0, a.y + a.height / 2.0),
            SplitAxis::Vertical => Point::new(a.x + a.width / 2.0, (a.y + a.height + b.y) / 2.0),
        };
        let names = [named(first.leaves().last()), named(second.leaves().first())];
        out.push(Gap {
            axis: *axis,
            names,
            at,
        });
        gaps(first, out);
        gaps(second, out);
    }
}

impl Run {
    /// Press the middle of a gap of the tab in front, picked at
    /// random: it takes a divider of that gap's axis, or, zoomed, none.
    pub(super) fn press(&mut self) -> &'static str {
        let tab = &self.mux.tabs[self.mux.current_tab];
        let mut found = Vec::new();
        gaps(&tab.root, &mut found);
        if found.is_empty() {
            return "press (no gap)";
        }
        let gap = found.swap_remove(self.dice.below(found.len()));
        let taken = tab.divider_at(gap.at);
        if tab.is_zoomed() {
            assert_eq!(taken, None, "press at {:?}, zoomed", gap.at);
            return "press (zoomed)";
        }
        let divider = taken.unwrap_or_else(|| panic!("press: no divider at {:?}", gap.at));
        assert_eq!(divider.axis(), gap.axis, "press at {:?}", gap.at);
        self.held = Some(Hold {
            tab: tab.id,
            divider,
            names: gap.names,
            leaves: tab.root.leaf_ids(),
        });
        "press"
    }

    /// Drag the divider held to a point picked at random. Zoomed, or
    /// with a leaf that names it gone, it is gone and nothing moves;
    /// with the tab's leaves as at the press, it is not gone. Moved,
    /// every ratio stays in its range.
    pub(super) fn drag(&mut self) -> &'static str {
        let Some(hold) = self.held.take() else {
            return "drag (nothing held)";
        };
        let Some(tab) = self.mux.tabs.iter_mut().find(|tab| tab.id == hold.tab) else {
            return "drag (its tab closed)";
        };
        let x = ROOM.x - 50.0 + num::f32_from_usize(self.dice.below(3_100));
        let y = ROOM.y - 50.0 + num::f32_from_usize(self.dice.below(2_100));
        let (zoomed, now, before) = (tab.is_zoomed(), tab.root.leaf_ids(), ratios(&tab.root));
        let moved = tab.move_divider(hold.divider, Point::new(x, y), FLOOR);
        let lost = hold.names.iter().find(|(id, _)| !now.contains(id));
        let at = format!("drag of {:?} to ({x}, {y}), tab {}", hold.names, tab.id);
        if zoomed || lost.is_some() {
            assert_eq!(
                (moved, ratios(&tab.root)),
                (DividerMove::Gone, before),
                "{at}"
            );
        } else if now == hold.leaves {
            assert_ne!(moved, DividerMove::Gone, "{at}");
        }
        if moved == DividerMove::Moved {
            let all = ratios(&tab.root);
            assert!(all.iter().all(|r| RATIO_RANGE.contains(r)), "{at}: {all:?}");
            self.counts.dragged += 1;
        }
        let surface_gone = lost.is_some_and(|(_, surface)| *surface);
        self.counts.gone_with_surface += u32::from(surface_gone && !zoomed);
        self.held = Some(hold);
        "drag"
    }

    /// Write the layout, read it back and restore it in a new mux:
    /// each tab's shells come back with no surface, the focus on the
    /// shell in front, zoomed only where a shell was zoomed over other
    /// shells.
    pub(super) fn save(&mut self) -> &'static str {
        let layout = self.mux.layout().expect("every tab holds a shell");
        layout.validate().unwrap();
        let read = Layout::from_toml(&layout.to_toml().unwrap()).unwrap();
        assert_eq!(read, layout);
        let (mut back, _) = counted_mux(0);
        back.restore(&read, |_| seed(0, 80, 24)).unwrap();
        assert_eq!(back.current_tab, self.mux.current_tab);
        assert_eq!(back.tabs.len(), self.mux.tabs.len());
        for (tab, again) in self.mux.tabs.iter().zip(&back.tabs) {
            let shells = tab.root.ids();
            let front = tab.shell_in_front().map(|pane| pane.id);
            let zoomed = tab.is_zoomed() && tab.focused_pane().is_some() && shells.len() > 1;
            let place = again.root.ids().iter().position(|id| *id == again.focus);
            let was = (
                front.and_then(|id| shells.iter().position(|s| *s == id)),
                zoomed,
            );
            let shown = (place, again.is_zoomed());
            assert_eq!(
                (shown, again.root.ids().len()),
                (was, shells.len()),
                "tab {}",
                tab.id
            );
            assert!(again.surfaces().is_empty(), "tab {}", tab.id);
        }
        self.counts.saved += 1;
        "save"
    }
}
