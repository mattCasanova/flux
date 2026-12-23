use flux_math::GridSize;
use flux_paneframe::PaneFrame;

use crate::fills::Fills;
use crate::pane_shell::PaneShell;
use crate::reason::Reason;
use crate::shell::{MakeShell, NoShell, ShellStart};
use crate::typing::Typing;

// What fills one pane: what it holds (a shell, or why it has none),
// the size that was last told, whether it was last told it is on
// screen, and the last frame it gave. It is made with a frame and
// never without one, so a pane that has content has something to
// show. What every pane has is a field here; what only a pane with
// a shell has is the shell's own (`PaneShell`).
#[derive(Debug)]
pub(crate) struct PaneContent {
    fills: Fills,
    told: GridSize,
    shown: bool,
    frame: PaneFrame,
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
            fills: Fills::Shell(shell),
            told: start.size,
            shown: true,
            // A shell that gave no first frame has said so itself:
            // its pane is drawn empty until it gives one.
            frame: first.unwrap_or_else(|| PaneFrame::new(start.size, Vec::new())),
        };
        let _nothing_new = content.show(on_screen);
        Ok(content)
    }

    pub(crate) fn saying(size: GridSize, why: &NoShell) -> Self {
        let reason = Reason::of(why);
        Self {
            frame: reason.frame(size),
            fills: Fills::Reason(reason),
            told: size,
            shown: true,
        }
    }

    // What fills the pane is told `size` only when that is not the
    // size it has, and its frame is then taken again: given none,
    // the pane keeps the frame it had. True when it was told.
    pub(crate) fn tell(&mut self, size: GridSize) -> bool {
        if self.told == size {
            return false;
        }
        self.told = size;
        if let Some(frame) = self.fills.tell(size) {
            self.frame = frame;
        }
        true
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
        let new = frame.is_some();
        if let Some(frame) = frame {
            self.frame = frame;
        }
        new
    }

    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> bool {
        self.fills.type_in(typing)
    }

    pub(crate) const fn frame(&self) -> &PaneFrame {
        &self.frame
    }
}
