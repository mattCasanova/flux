mod answers;
mod color_question;
mod constants;
mod cuts;
mod feed;
mod frame;
mod lost;
mod marks;
mod output;
mod scrolled;
mod setup;
mod terminal;

// What a shell on a terminal is told the terminal is: the screen's
// to say, handed up so that whoever starts a shell need not name
// the screen's crate.
pub use cuts::Prompt;
pub use flux_screenbuffer::{COLORTERM, TERM};
pub use setup::TerminalSetup;
pub use terminal::Terminal;
