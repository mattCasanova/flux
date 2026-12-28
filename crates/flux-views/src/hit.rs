use flux_keys::Action;
use flux_mux::{Divider, PaneId};
use flux_settings::Part;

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
    // The menu that is open, over whatever is under it.
    Menu(MenuHit),
    // The strip at the window's foot.
    Foot(FootHit),
    // The settings page, where the tab in front is its.
    Page(PageHit),
}

impl Hit {
    // Whether a pointer resting there changes what is drawn: a wash,
    // a mark, a tooltip. A move between two places that show nothing
    // has nothing to draw again.
    #[must_use]
    pub const fn shows_the_pointer(self) -> bool {
        match self {
            Self::Button(_)
            | Self::Sidebar(SidebarHit::Row(_) | SidebarHit::Close(_) | SidebarHit::More(_))
            | Self::Menu(MenuHit::Row(_))
            | Self::Foot(FootHit::Folder | FootHit::Branch)
            | Self::Page(PageHit::Section(_) | PageHit::Row(..)) => true,
            Self::Sidebar(SidebarHit::Search | SidebarHit::Edge | SidebarHit::Ground)
            | Self::Pane(_)
            | Self::Gap(_)
            | Self::Menu(MenuHit::Ground)
            | Self::Foot(FootHit::Changes | FootHit::Ground)
            | Self::Page(PageHit::Ground) => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarHit {
    // By its place among the rows the sidebar was given.
    Row(usize),
    // The button over a row that closes its tab, by that row.
    Close(usize),
    // The button beside it, for the rest there is to do with its tab.
    More(usize),
    // The field over the rows, its icon with it.
    Search,
    // Its right edge, which a drag moves.
    Edge,
    // Anywhere else on it. The panel is over the panes where a rail
    // is open, so its blank parts are its own and no pane's.
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuHit {
    // By its number among all of the menu's, in view or not.
    Row(usize),
    // Its edge, and the line that says how many there are.
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FootHit {
    // A button, by what it says.
    Folder,
    Branch,
    // The count of what is changed, which is no button.
    Changes,
    // Between two of them, or beside the last.
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageHit {
    // A section's name in the list at the left, by its place there.
    Section(usize),
    // A row, by its place among the section's, in view or not, and the
    // part of it.
    Row(usize, Part),
    // Anywhere else on it.
    Ground,
}
