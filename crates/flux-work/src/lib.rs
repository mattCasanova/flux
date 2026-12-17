//! Work Flux does off its main thread, and the time it takes: a
//! stopwatch, for how long a piece of real work took and whether it
//! has run past its time limit.

mod stopwatch;

pub use stopwatch::Stopwatch;
