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
            Self::Sidebar(SidebarHit::Search | SidebarHit::Edge | SidebarHit::Ground)
            | Self::Pane(_)
            | Self::Gap(_) => false,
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
    // Anywhere else on it. The panel is over the panes where a rail
    // is open, so its blank parts are its own and no pane's.
    Ground,
}
