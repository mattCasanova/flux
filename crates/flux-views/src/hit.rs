use flux_keys::Action;

// What is under a point, as the views drew it. A view never says what
// a press there does: the same place means one thing to a left press,
// another to a right one and another to a pointer resting on it, and
// only the engine knows the rest of what that takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(
    variant_size_differences,
    reason = "a hit is one small value made for a pointer event and dropped; boxing a row's place to even the sizes would cost more than it saves"
)]
pub enum Hit {
    // A button that does one fixed thing, wherever it is drawn.
    Button(Action),
    Sidebar(SidebarHit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarHit {
    // By its place among the rows the sidebar was given.
    Row(usize),
}
