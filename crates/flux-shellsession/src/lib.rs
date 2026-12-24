mod constants;
mod error;
mod fair_lock;
mod outbox;
mod reader;
mod session;
mod shared;
mod told;
mod waiting;
mod wakes;

pub use error::{ResizeError, StartError};
// What a shell is to be told the terminal is, for whoever makes the
// `Launch` a session is started with.
pub use flux_terminal::{COLORTERM, TERM};
pub use outbox::Sent;
pub use session::ShellSession;
