// The old Flux's: how much of a Mac window's top left its red, yellow
// and green buttons cover, with the gap after them. Elsewhere the
// system draws the title bar outside what Flux draws, and covers
// nothing.
pub(crate) const BUTTONS_WIDTH: f32 = if cfg!(target_os = "macos") { 78.0 } else { 0.0 };

// The strip at a window's top that it is dragged by, and how much of it
// a screen must hold for a pointer to take hold of it: what makes a
// place kept from an earlier run one to open at.
pub(crate) const STRIP_HEIGHT: f32 = 28.0;
pub(crate) const STRIP_LEAST_ACROSS: f32 = 40.0;
pub(crate) const STRIP_LEAST_DOWN: f32 = 10.0;
