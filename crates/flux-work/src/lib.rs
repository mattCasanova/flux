//! Work Flux does off its main thread: a pool of a few named worker
//! threads that send each answer back and wake the main thread, a flag
//! that asks a job to stop, and a stopwatch for how long work took
//! and whether it has run past its time limit.

mod cancel;
mod pool;
mod stopwatch;

pub use cancel::Cancel;
pub use pool::{Pool, Wake};
pub use stopwatch::Stopwatch;
