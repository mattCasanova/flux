mod answers;
mod batch;
mod cleared;
mod clipboard;
mod color_question;
mod constants;
mod cuts;
mod feed;
mod frame;
mod input_box;
mod lost;
mod marks;
mod modes;
mod notice;
mod output;
mod picked;
mod pieces;
mod program;
mod progress;
mod selected;
mod setup;
mod shown;
mod status;
mod terminal;
mod titles;
mod view;
mod waits;
mod words;

// What a shell on a terminal is told the terminal is, and what cells a line
// takes there: the screen's to say, handed up so that nobody else need
// name the screen's crate.
pub use cuts::Prompt;
pub use flux_screenbuffer::{COLORTERM, TERM, TERM_PROGRAM, TERM_PROGRAM_VERSION, cells_of};
pub use setup::TerminalSetup;
pub use terminal::Terminal;
