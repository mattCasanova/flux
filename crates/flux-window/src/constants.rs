// The old Flux's: how much of a Mac window's top left its red, yellow
// and green buttons cover, with the gap after them. Elsewhere the
// system draws the title bar outside what Flux draws, and covers
// nothing.
pub(crate) const BUTTONS_WIDTH: f32 = if cfg!(target_os = "macos") { 78.0 } else { 0.0 };
