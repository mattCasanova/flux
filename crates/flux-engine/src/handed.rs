use std::time::{Instant, SystemTime};

use flux_font::{CellPixels, Measure};

// What the engine hands the router with a call: the things the
// app's state has none of its own. `text` measures for the layout,
// the same in a draw and in the hit a press lands on, and gives the
// terminal's cell. `pixels` gives that cell in the pixels it is
// drawn with, for a shell's PTY and for nothing that lays out or
// draws: it is asked where the panes are kept, with the font's size
// of that moment, and handed on as it is. `now` is the moment of the
// call: nothing under the router asks the time. One thing more to
// be handed with each call is a field here, not one more argument
// of thirty functions.
#[derive(Clone, Copy, Debug)]
pub struct Handed<'a> {
    pub text: &'a dyn Measure,
    pub pixels: &'a dyn CellPixels,
    pub now: Instant,
    // The same moment by the calendar, for what is kept once Flux has closed.
    pub date: SystemTime,
    // How many of the window's points one of Flux's is at this call.
    // `text` measures in Flux's and all is laid out in them; the title
    // bar alone is the window's (`Root`).
    pub zoom: f32,
}
