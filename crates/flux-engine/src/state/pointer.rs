use flux_font::Measure;
use flux_input::PointerShape;
use flux_math::Point;
use flux_mux::Axis;
use flux_views::{Hit, SidebarHit, View as _};

use super::State;

// The pointer's part of the state: where it is, what is under it,
// what holds it, and what it is drawn as.
#[expect(
    clippy::multiple_inherent_impl,
    reason = "one type in two files, so that neither grows long: the rest of it is in `state.rs`"
)]
impl State {
    // What is under the pointer is what the views mark there, so the
    // pointer coming onto a thing that shows it, or off one, is all
    // that redraws.
    // While a part holds the pointer, a move is that part's and
    // nothing is asked what is under it.
    pub(super) fn point(&mut self, pointer: Option<Point>, text: &dyn Measure) -> bool {
        let Some(held) = self.held() else {
            let before = self.shown_under_the_pointer(text);
            self.pointer = pointer;
            return self.shown_under_the_pointer(text) != before;
        };
        self.pointer = pointer;
        let Some(at) = pointer else {
            return false;
        };
        match held {
            // The sidebar's left is the window's.
            Held::SidebarEdge => self.sidebar.drag(at.x),
            // A gap whose pane closed is let go by this move, which
            // may bring the pointer, free again, onto a thing that
            // shows it. While the gap is held nothing is under it.
            Held::Gap(_) => {
                let room = self.panes_room();
                let moved = self.main_area.drag(at, room, &mut self.mux);
                moved || self.shown_under_the_pointer(text).is_some()
            }
        }
    }

    // What under the pointer is drawn differently for its being
    // there: a move onto, or off, anything else redraws nothing.
    fn shown_under_the_pointer(&self, text: &dyn Measure) -> Option<Hit> {
        self.under_the_pointer(text)
            .filter(|hit| hit.shows_the_pointer())
    }

    // Nothing, while a part holds the pointer: no row is marked and
    // no tooltip shown under a pointer that is dragging.
    pub(super) fn under_the_pointer(&self, text: &dyn Measure) -> Option<Hit> {
        let at = self.free_pointer()?;
        self.root().hit(self.bounds(), self.context(text), at)
    }

    pub(super) const fn free_pointer(&self) -> Option<Point> {
        if self.held().is_some() {
            None
        } else {
            self.pointer
        }
    }

    // Each part keeps its own hold; this is the one place that asks
    // them all, so a new thing to hold is a new arm wherever a hold
    // matters.
    const fn held(&self) -> Option<Held> {
        if self.sidebar.holds_pointer() {
            return Some(Held::SidebarEdge);
        }
        match self.main_area.held_axis() {
            Some(axis) => Some(Held::Gap(axis)),
            None => None,
        }
    }

    // The old Flux's: the resize arrows over the sidebar's edge or a
    // gap between panes, and for as long as one is held, wherever the
    // pointer goes.
    pub fn pointer_shape(&self, text: &dyn Measure) -> PointerShape {
        match self.held() {
            Some(Held::SidebarEdge) => PointerShape::SplitAcross,
            Some(Held::Gap(axis)) => arrows_along(axis),
            None => match self.under_the_pointer(text) {
                Some(Hit::Sidebar(SidebarHit::Edge)) => PointerShape::SplitAcross,
                Some(Hit::Gap(gap)) => arrows_along(gap.axis()),
                Some(
                    Hit::Button(_)
                    | Hit::Pane(_)
                    | Hit::Sidebar(SidebarHit::Row(_) | SidebarHit::Search),
                )
                | None => PointerShape::Arrow,
            },
        }
    }
}

// What holds the pointer: every move is its own until it lets go.
#[derive(Clone, Copy)]
enum Held {
    SidebarEdge,
    Gap(Axis),
}

// The gap of a split across moves left and right, and of one down, up
// and down.
const fn arrows_along(axis: Axis) -> PointerShape {
    match axis {
        Axis::Across => PointerShape::SplitAcross,
        Axis::Down => PointerShape::SplitDown,
    }
}
