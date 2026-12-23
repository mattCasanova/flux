use std::sync::Once;

// A should-not-happen of a screen is said once a screen, by the
// first of its kind. The rows and the cursor are read at every
// frame, so a line each time it is met would be a line a cell, or
// a line a frame, for as long as the screen lives.
#[derive(Debug)]
pub(crate) struct SaidOnce(Once);

impl SaidOnce {
    pub(crate) const fn new() -> Self {
        Self(Once::new())
    }

    pub(crate) fn say(&self, say: impl FnOnce()) {
        self.0.call_once(say);
    }
}
