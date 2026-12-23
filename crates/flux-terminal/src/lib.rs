mod answers;
mod color_question;
mod constants;
mod feed;
mod terminal;

// What a shell on a terminal is told the terminal is: the screen's
// to say, handed up so that whoever starts a shell need not name
// the screen's crate.
pub use flux_screenbuffer::{COLORTERM, TERM};
pub use terminal::Terminal;
