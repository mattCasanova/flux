// The old Flux's: each tab will start a shell, and a saved layout is
// held to the same number.
pub(crate) const MAX_TABS: usize = 64;
// The most panes in one tab, and in all of them. The old Flux held
// only a saved layout to these, and a split made in the window to
// nothing; here a split is held to them too, so no layout can be
// made that would not be read back. Each pane will start a shell.
pub(crate) const MAX_PANES_PER_TAB: usize = 32;
pub(crate) const MAX_PANES: usize = 128;
// The old Flux's: the room between the two sides of a split, in
// points.
pub(crate) const GAP: f32 = 14.0;
// The old Flux's: moving the focus, a point to the side of the way
// asked counts as this many along it.
pub(crate) const SIDEWAYS_COST: f32 = 2.0;

// What a tab is called by its folder.
pub(crate) const HOME_TITLE: &str = "~";
pub(crate) const ROOT_TITLE: &str = "/";
pub(crate) const NO_FOLDER_TITLE: &str = "shell";
