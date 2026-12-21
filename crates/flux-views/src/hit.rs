use flux_keys::Action;
use flux_mux::{Divider, PaneId};

// What is under a point, as the views drew it. A view never says what
// a press there does: the same place means one thing to a left press,
// another to a right one and another to a pointer resting on it, and
// only the engine knows the rest of what that takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    // A button that does one fixed thing, wherever it is drawn.
    Button(Action),
    Sidebar(SidebarHit),
    // A pane of the tab in front: anywhere inside it.
    Pane(PaneId),
    // The gap between two panes, which a drag moves: which gap, and
    // where in it, as the mux says.
    Gap(Divider),
}

impl Hit {
    // Whether a pointer resting there changes what is drawn: a wash,
    // a mark, a tooltip. A move between two places that show nothing
    // has nothing to draw again.
    #[must_use]
    pub const fn shows_the_pointer(self) -> bool {
        match self {
            Self::Button(_) | Self::Sidebar(SidebarHit::Row(_)) => true,
            Self::Sidebar(SidebarHit::Search | SidebarHit::Edge) | Self::Pane(_) | Self::Gap(_) => {
                false
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarHit {
    // By its place among the rows the sidebar was given.
    Row(usize),
    // The field over the rows, its icon with it.
    Search,
    // Its right edge, which a drag moves.
    Edge,
}

#[cfg(test)]
mod tests {
    use flux_keys::Action;
    use flux_math::{Point, Rect};
    use flux_mux::{Axis, Mux};

    use super::{Hit, SidebarHit};
    use crate::MainArea;

    #[test]
    fn a_button_and_a_row_show_the_pointer_and_the_search_field_and_the_edge_do_not() {
        assert!(Hit::Button(Action::NewTab).shows_the_pointer());
        assert!(Hit::Sidebar(SidebarHit::Row(0)).shows_the_pointer());
        assert!(!Hit::Sidebar(SidebarHit::Search).shows_the_pointer());
        assert!(!Hit::Sidebar(SidebarHit::Edge).shows_the_pointer());
    }

    #[test]
    fn a_pane_and_a_gap_show_nothing_of_a_pointer_resting_on_them() {
        let mut mux = Mux::new(None);
        let room = Rect::new(0.0, 0.0, 1000.0, 600.0);
        MainArea::split(Axis::Across, room, &mut mux).unwrap_or_else(|error| panic!("{error}"));
        let on_the_gap = Point::new(500.0, 300.0);
        let tab = mux.current_tab().unwrap_or_else(|| panic!("a tab"));
        assert!(!Hit::Pane(tab.focus()).shows_the_pointer());
        let gap = tab.divider_at(on_the_gap, room);
        assert_eq!(
            gap.map(|gap| Hit::Gap(gap).shows_the_pointer()),
            Some(false)
        );
    }
}
