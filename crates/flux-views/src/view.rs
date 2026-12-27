use std::path::Path;
use std::time::Instant;

use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_keys::Keymap;
use flux_math::{Point, Rect};
use flux_mux::{Mux, PaneId};
use flux_notices::Notice;
use flux_theme::Theme;

use crate::frames::Frames;
use crate::hit::Hit;
use crate::over::Over;
use crate::terminal_style::TerminalStyle;

// What every view reads and none owns, like SwiftUI's environment.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub theme: &'a Theme,
    // The moment of the draw or the hit, as whoever reads the clock
    // hands it: a view that moves is where it is at this moment.
    pub now: Instant,
    // Where the pointer is, while it is over the window.
    pub pointer: Option<Point>,
    // Which keys run what, for a view that shows them.
    pub keymap: &'a Keymap,
    pub text: &'a dyn Measure,
    // What Flux is about, for whatever shows it: the tabs, and the
    // home folder their titles are cut short by.
    pub tabs: &'a Mux,
    pub home: Option<&'a Path>,
    // What each pane's shell shows, and how the settings say its
    // text is drawn.
    pub frames: &'a dyn Frames,
    pub terminal: TerminalStyle,
    // The pane that has the keyboard: the one a key typed now would
    // go to, while the window has the keyboard. None while
    // something else has the keys (the sidebar's search) or the
    // window has not the keyboard: no view needs the two apart, and
    // whoever hands this in says it once. A pane's cursor is drawn
    // by it.
    pub has_keyboard: Option<PaneId>,
    // False in the half of a blinking cursor's turn it is not drawn in:
    // then the pane that is typed at has none, and a caret in its box has
    // none. A cursor nobody types at does not blink.
    pub cursor_is_on: bool,
    // What Flux has to say at this moment, if anything.
    pub notice: Option<&'a Notice>,
    // What lies over the whole window, while anything does.
    pub over: Option<Over<'a>>,
}

// Something on screen. `draw` cannot change it, and `draw` and `hit`
// lay out from the same bounds, so a press lands on what was drawn
// there. One with state of its own holds it (`Sidebar`, `TextField`);
// one with none is a plain value built for a draw (`IconButton`).
pub trait View {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList);
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit>;
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Instant;

    use flux_math::Point;
    use flux_mux::Tab;
    use flux_testscene::{Given, HalfItsSize, TERMINAL_FONT};

    use super::Context;
    use crate::terminal_style::TerminalStyle;

    // `Given` is `flux-testscene`'s, which cannot name `Context`: it
    // would be built against a `flux-views` that is not the one under
    // test. So what the tests call on it is a trait of their own.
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
                // The pane in focus, in a window with the keyboard.
                has_keyboard: self.tabs.current_tab().map(Tab::focus),
                cursor_is_on: true,
                notice: None,
                over: None,
            }
        }
    }
}
