mod frame;
mod modes;

// What a strip says is these, so whoever draws one names only this
// crate.
pub use flux_blocks::{BlockId, Command, CommandLine, End, Headed, HiddenBytes, Run, Strip};
pub use frame::{Latest, PaneFrame, RowRun};
pub use modes::{Modes, Screen};
