mod constants;
mod given;
mod keys;
mod measure;

// No crate ships this one: it is only ever a `[dev-dependencies]`
// entry. What the tests of the views and of the engine build a scene
// from. It names no type of either: a crate's own unit tests are
// another build of it, whose types are not the ones a helper crate
// was built against. So each of them makes its own `Context`.
pub use constants::{
    CELL, CELL_PIXELS, HOME, KEYBOARD, SIDEBAR_CHORD, STRIP_HEIGHT, TERMINAL, TERMINAL_FONT,
    TERMINAL_SIZE,
};
pub use given::{Given, default_theme, given, given_tabs};
pub use keys::{named, typed};
pub use measure::{HalfItsSize, WithCell, WithPixels};
