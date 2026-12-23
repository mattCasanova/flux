use flux_math::Point;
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
            pointer,
            keymap: &self.keymap,
            text: &HalfItsSize,
            tabs: &self.tabs,
            home: self.home.as_deref(),
            frames: &self.frames,
            terminal: TerminalStyle {
                font: TERMINAL_FONT,
                bold_is_bright: true,
            },
            notice: None,
        }
    }
}
