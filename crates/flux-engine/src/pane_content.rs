use std::mem;

use flux_math::GridSize;
use flux_mux::PaneId;
use flux_paneframe::{Latest, PaneFrame};

use crate::reason::Reason;
use crate::shell::{EngineShell, MakeShell, NoShell, ShellStart};

// What fills one pane: its shell, the size that shell was last told,
// whether it was last told it is on screen, and the last frame it
// gave. It is made with a frame and never without one, so a pane
// that has content has something to show. What a pane comes to have
// besides (a title, a place scrolled to, its input box) is a field
// here, not a map beside this one's.
#[derive(Debug)]
pub(crate) struct PaneContent {
    pane: PaneId,
    fills: Fills,
    told: GridSize,
    shown: bool,
    frame: PaneFrame,
    ended: bool,
}

// A pane holds a shell, or, where none could be started and the pane
// stays open all the same, the reason. It is closed as any pane is:
// nothing here needs ending but a shell, which its drop ends.
#[derive(Debug)]
enum Fills {
    Shell(Box<dyn EngineShell>),
    Reason(Reason),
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
        let mut content = Self {
            pane: start.pane,
            fills: Fills::Shell(maker.make(start)?),
            told: start.size,
            shown: true,
            frame: PaneFrame::new(start.size, Vec::new()),
            ended: false,
        };
        if !content.take() {
            log::error!(
                "the shell made for {:?} gave no frame at its first take: the pane is drawn empty",
                start.pane
            );
        }
        let _nothing_new = content.show(on_screen);
        Ok(content)
    }

    pub(crate) fn saying(pane: PaneId, size: GridSize, why: &NoShell) -> Self {
        let reason = Reason::of(why);
        Self {
            pane,
            frame: reason.frame(size),
            fills: Fills::Reason(reason),
            told: size,
            shown: true,
            ended: false,
        }
    }

    // Its shell is told `size` only when that is not the size it
    // has, and its frame is then taken again. True when it was.
    pub(crate) fn tell(&mut self, size: GridSize) -> bool {
        if self.told == size {
            return false;
        }
        self.told = size;
        match &mut self.fills {
            Fills::Shell(shell) => {
                shell.resize(size);
                if !self.take() {
                    log::error!(
                        "a shell told it is {size:?} gave no frame at the take after: the pane keeps the frame it had"
                    );
                }
            }
            Fills::Reason(reason) => self.frame = reason.frame(size),
        }
        true
    }

    // Its shell is told whether its pane is on screen only when
    // that has changed. Shown again, what it has is taken at once:
    // it woke nobody for what its screen came to show meanwhile.
    // True when that gave a frame.
    pub(crate) fn show(&mut self, shown: bool) -> bool {
        if self.shown == shown {
            return false;
        }
        self.shown = shown;
        if let Fills::Shell(shell) = &mut self.fills {
            shell.show(shown);
        }
        shown && self.take()
    }

    pub(crate) const fn shown(&self) -> bool {
        self.shown
    }

    // The one place a `Latest` is taken apart, with every field
    // named: a field it gains (what happened since the last take)
    // stops the build here, so nothing that is given once is dropped
    // unseen. The frame is kept whether or not the pane is on
    // screen. No frame is the shell saying its screen shows what its
    // last frame did. True when there was one.
    pub(crate) fn take(&mut self) -> bool {
        let Fills::Shell(shell) = &mut self.fills else {
            return false;
        };
        let Latest { frame, ended } = shell.latest();
        if ended && !mem::replace(&mut self.ended, true) {
            self.shell_ended();
        }
        let new = frame.is_some();
        if let Some(frame) = frame {
            self.frame = frame;
        }
        new
    }

    // Said once, by the pane's id and nothing of what it printed.
    // The pane keeps its last frame. Closing it on its shell's end
    // is step T4b, which starts here.
    fn shell_ended(&self) {
        log::info!("the shell of {:?} has ended", self.pane);
    }

    pub(crate) const fn frame(&self) -> &PaneFrame {
        &self.frame
    }
}
