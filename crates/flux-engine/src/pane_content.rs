use std::mem;
use std::path::Path;
use std::time::Instant;

use flux_keys::KeyboardReport;
use flux_math::TerminalSize;
use flux_paneframe::PaneFrame;
use flux_views::RowSays;

use crate::branches::{BranchAsked, BranchRead};
use crate::fills::Fills;
use crate::pane_shell::PaneShell;
use crate::reason::Reason;
use crate::run_time::RunTime;
use crate::scrolling::Scrolling;
use crate::shell::{MakeShell, NoShell, ShellStart};
use crate::typing::{Typed, Typing};

// What fills one pane: what it holds (a shell, or why it has none),
// the size that was last told, its cells and a cell's pixels,
// whether it was last told it is on screen, and the last frame it
// gave. It is made with a frame and never without one, so a pane
// that has content has something to show. What every pane has is a
// field here; what only a pane with a shell has is the shell's own
// (`PaneShell`).
#[derive(Debug)]
pub(crate) struct PaneContent {
    fills: Fills,
    told: TerminalSize,
    shown: bool,
    frame: PaneFrame,
}

// What came of handing a pane's content a size. Whether it was told
// and whether what the pane shows changed are two things: the same
// cells of other pixels are told, for the shell's PTY, and show
// what they did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Telling {
    // It is the size the content has, and nothing was told.
    Same,
    Told { new_frame: bool },
}

impl PaneContent {
    // A pane not on screen has a shell all the same, started at the
    // size the pane would hold there, and told at once that it is
    // not shown.
    pub(crate) fn start(
        maker: &mut dyn MakeShell,
        start: ShellStart<'_>,
        on_screen: bool,
    ) -> Result<Self, NoShell> {
        let (shell, first) = PaneShell::start(start.pane, maker.make(start)?);
        let mut content = Self {
            fills: Fills::Shell(Box::new(shell)),
            told: start.size,
            shown: true,
            // A shell that gave no first frame has said so itself:
            // its pane is drawn empty until it gives one.
            frame: first.unwrap_or_else(|| PaneFrame::new(start.size.grid, Vec::new())),
        };
        let _nothing_new = content.show(on_screen);
        Ok(content)
    }

    pub(crate) fn saying(size: TerminalSize, why: &NoShell) -> Self {
        let reason = Reason::of(why);
        Self {
            frame: reason.frame(size.grid),
            fills: Fills::Reason(reason),
            told: size,
            shown: true,
        }
    }

    // What fills the pane is told `size` only when that is not the
    // size it has, in its cells, a cell's pixels or its heights, and its
    // frame is then taken again: given none, the pane keeps the
    // frame it had.
    pub(crate) fn tell(&mut self, size: TerminalSize) -> Telling {
        if self.told == size {
            return Telling::Same;
        }
        let was = mem::replace(&mut self.told, size);
        let frame = self.fills.tell(size, was);
        Telling::Told {
            new_frame: self.keep(frame),
        }
    }

    // What fills the pane is told whether it is on screen only when
    // that has changed. Shown again, what it has is taken at once:
    // it woke nobody for what its screen came to show meanwhile.
    // True when that gave a frame.
    pub(crate) fn show(&mut self, shown: bool) -> bool {
        if self.shown == shown {
            return false;
        }
        self.shown = shown;
        self.fills.show(shown);
        shown && self.take()
    }

    pub(crate) const fn shown(&self) -> bool {
        self.shown
    }

    // The frame is kept whether or not the pane is on screen. True
    // when there was one.
    pub(crate) fn take(&mut self) -> bool {
        let frame = self.fills.take();
        self.keep(frame)
    }

    // What the pane shows is new where typing changed it: typing
    // puts a view that was scrolled back at rest.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<bool> {
        self.fills.type_in(typing).map(|frame| self.keep(frame))
    }

    // True when what the pane shows changed: its shell is asked
    // what it has before its program is told.
    pub(crate) fn report_keyboard(&mut self, report: KeyboardReport) -> bool {
        let frame = self.fills.report_keyboard(report);
        self.keep(frame)
    }

    // True when the wheel moved the pane's view.
    pub(crate) fn scroll(&mut self, scrolling: Scrolling) -> bool {
        let frame = self.fills.scroll(scrolling);
        self.keep(frame)
    }

    // A frame given is the one the pane shows from now on; given
    // none, it keeps the one it had. True when there was one.
    fn keep(&mut self, frame: Option<PaneFrame>) -> bool {
        let new = frame.is_some();
        if let Some(frame) = frame {
            self.frame = frame;
        }
        new
    }

    pub(crate) fn folder(&self) -> Option<&Path> {
        self.fills.folder()
    }

    pub(crate) fn branch_to_ask(&mut self) -> Option<BranchAsked> {
        self.fills.branch_to_ask()
    }

    // True when a header may say it.
    pub(crate) fn branch_is(&mut self, read: BranchRead) -> bool {
        let frame = self.fills.branch_is(read);
        self.keep(frame)
    }

    pub(crate) fn says(&self) -> RowSays {
        self.fills.says()
    }

    pub(crate) const fn row_changed(&mut self) -> bool {
        self.fills.row_changed()
    }

    // A command its shell was seen to run in this change began now.
    pub(crate) fn stamp(&mut self, now: Instant) {
        if let Some(run_time) = self.fills.run_time_mut() {
            run_time.stamp(now);
        }
    }

    pub(crate) fn running_since(&self) -> Option<Instant> {
        self.fills.run_time().and_then(RunTime::since)
    }

    // The time a command has run is drawn again as it goes on only while
    // it is there to be seen.
    fn shows_a_time(&self) -> bool {
        self.shown && self.frame.shows_a_running_command()
    }

    pub(crate) fn next_tick(&self) -> Option<Instant> {
        self.fills
            .run_time()
            .filter(|_| self.shows_a_time())
            .and_then(RunTime::next_tick)
    }

    pub(crate) fn tick(&mut self, now: Instant) -> bool {
        self.shows_a_time()
            && self
                .fills
                .run_time_mut()
                .is_some_and(|run_time| run_time.tick(now))
    }

    pub(crate) const fn ended(&self) -> bool {
        self.fills.ended()
    }

    pub(crate) const fn frame(&self) -> &PaneFrame {
        &self.frame
    }
}
