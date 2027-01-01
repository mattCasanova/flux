// The old Flux's: each tab will start a shell, and a saved layout is
// held to the same number.
pub(crate) const MAX_TABS: usize = 64;
// The most panes in one tab. The old Flux held only a saved layout
// to this, and a split made in the window to nothing; here a split is
// held to it too, so no layout can be made that would not be read
// back. Each pane will start a shell. (The old Flux also held a saved
// layout to 128 panes in all; with a split refused where its panes
// would be too small to use, that number is never reached.)
pub(crate) const MAX_PANES_PER_TAB: usize = 32;
// The old Flux's: the room between the two sides of a split, in
// points.
pub(crate) const GAP: f32 = 14.0;
// A new split: each side has half.
pub(crate) const EVEN: f32 = 0.5;
// The old Flux's: the least and the most of a split's room its first
// side may be dragged to. Past these a pane is too thin to see or to
// take hold of.
pub(crate) const RATIO_RANGE: (f32, f32) = (0.05, 0.95);
// The old Flux's: moving the focus, a point to the side of the way
// asked counts as this many along it.
pub(crate) const SIDEWAYS_COST: f32 = 2.0;

// What a tab is called by its folder.
pub(crate) const HOME_TITLE: &str = "~";
pub(crate) const ROOT_TITLE: &str = "/";
pub(crate) const NO_FOLDER_TITLE: &str = "shell";
// What a tab's name ends with while one of its panes hides the others.
// The old Flux said "zoomed"; "maximize" is Matt's word for it
// (2027-01-01).
pub(crate) const ZOOMED_MARK: &str = " (maximized)";
