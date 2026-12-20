use flux_keys::Action;
use flux_mux::PaneId;

// What is under a point, as the views drew it. A view never says what
// a press there does: the same place means one thing to a left press,
// another to a right one and another to a pointer resting on it, and
// only the engine knows the rest of what that takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    // A button that does one fixed thing, wherever it is drawn.
    Button(Action),
    Sidebar(SidebarHit),
    // A pane of the tab in front: anywhere inside it.
    Pane(PaneId),
}

impl Hit {
    // Whether a pointer resting there changes what is drawn: a wash,
    // a mark, a tooltip. A move between two places that show nothing
    // has nothing to draw again.
    #[must_use]
    pub const fn shows_the_pointer(self) -> bool {
        match self {
            Self::Button(_) | Self::Sidebar(SidebarHit::Row(_)) => true,
            Self::Sidebar(SidebarHit::Search | SidebarHit::Edge) | Self::Pane(_) => false,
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

    use super::{Hit, SidebarHit};

    #[test]
    fn a_button_and_a_row_show_the_pointer_and_the_search_field_and_the_edge_do_not() {
        assert!(Hit::Button(Action::NewTab).shows_the_pointer());
        assert!(Hit::Sidebar(SidebarHit::Row(0)).shows_the_pointer());
        assert!(!Hit::Sidebar(SidebarHit::Search).shows_the_pointer());
        assert!(!Hit::Sidebar(SidebarHit::Edge).shows_the_pointer());
    }

    #[test]
    fn a_pane_shows_nothing_of_a_pointer_resting_on_it() {
        let mux = flux_mux::Mux::new(None);
        let pane = mux.current_tab().map(flux_mux::Tab::focus);
        assert_eq!(
            pane.map(|id| Hit::Pane(id).shows_the_pointer()),
            Some(false)
        );
    }
}
