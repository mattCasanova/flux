use flux_keys::Action;

// What is under a point, as the views drew it. A view never says what
// a press there does: the same place means one thing to a left press,
// another to a right one and another to a pointer resting on it, and
// only the engine knows the rest of what that takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    // A button that does one fixed thing, wherever it is drawn.
    Button(Action),
    Sidebar(SidebarHit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarHit {
    // By its place among the rows the sidebar was given.
    Row(usize),
    // The field over the rows, its icon with it.
    Search,
}
