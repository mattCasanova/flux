mod constants;
mod error;
mod saver;
mod session;
mod text;

pub use error::{Holder, NotRestored, NotSaved, NotStarted, Unclaimed, Unread, Unwritten};
pub use saver::Saver;
pub use session::Session;
pub use text::{from_text, to_text};
