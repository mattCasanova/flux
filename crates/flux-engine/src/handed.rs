use std::time::Instant;

use flux_font::Measure;

// What the engine hands the switchboard with a call: the two things
// the app's state has none of its own. `text` measures for the
// layout, the same in a draw and in the hit a press lands on, and
// gives the terminal's cell. `now` is the moment of the call: nothing
// under the switchboard asks the time. A third thing to be handed
// with each call is a field here, not one more argument of thirty
// functions.
#[derive(Clone, Copy, Debug)]
pub struct Handed<'a> {
    pub text: &'a dyn Measure,
    pub now: Instant,
}
