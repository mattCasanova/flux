use std::time::Instant;

use flux_math::Point;
use flux_mux::Tab;
use flux_testscene::{Given, HalfItsSize, TERMINAL_FONT};
use flux_views::{Context, TerminalStyle};

// A test program cannot add methods to `Given`, another crate's
// type, and `flux-testscene` cannot name `Context`, so what the tests
// call on it is a trait of their own.
pub(crate) trait AsContext {
    fn context(&self, pointer: Option<Point>) -> Context<'_>;
}

impl AsContext for Given {
    fn context(&self, pointer: Option<Point>) -> Context<'_> {
        Context {
            theme: &self.theme,
            now: Instant::now(),
            pointer,
            keymap: &self.keymap,
            text: &HalfItsSize,
            tabs: &self.tabs,
            home: self.home.as_deref(),
            frames: &self.frames,
            terminal: TerminalStyle::new(TERMINAL_FONT),
            // The pane in focus, in a window with the keyboard: what a test
            // of anything else changes.
            has_keyboard: self.tabs.current_tab().map(Tab::focus),
            cursor_is_on: true,
            notice: None,
            over: None,
        }
    }
}
