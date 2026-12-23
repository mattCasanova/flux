use flux_math::GridSize;
use flux_paneframe::{Latest, PaneFrame};

use crate::shell::{EngineShell, MakeShell, ShellStart};

// What fills one pane: its shell, the size that shell was last told,
// and the last frame it gave. It is made with a frame and never
// without one, so a pane that has content has something to show.
// What a pane comes to have besides (a title, a place scrolled to,
// its input box) is a field here, not a map beside this one's.
#[derive(Debug)]
pub(crate) struct PaneContent {
    shell: Box<dyn EngineShell>,
    told: GridSize,
    frame: PaneFrame,
}

impl PaneContent {
    pub(crate) fn start(maker: &mut dyn MakeShell, start: ShellStart<'_>) -> Self {
        let mut shell = maker.make(start);
        let frame = take(shell.as_mut()).unwrap_or_else(|| {
            log::error!(
                "the shell made for {:?} gave no frame at its first take: the pane is drawn empty",
                start.pane
            );
            PaneFrame::new(start.size, Vec::new())
        });
        Self {
            shell,
            told: start.size,
            frame,
        }
    }

    // Its shell is told `size` only when that is not the size it
    // has, and its frame is then taken again. True when it was.
    pub(crate) fn tell(&mut self, size: GridSize) -> bool {
        if self.told == size {
            return false;
        }
        self.shell.resize(size);
        self.told = size;
        match take(self.shell.as_mut()) {
            Some(frame) => self.frame = frame,
            None => log::error!(
                "a shell told it is {size:?} gave no frame at the take after: the pane keeps the frame it had"
            ),
        }
        true
    }

    pub(crate) const fn frame(&self) -> &PaneFrame {
        &self.frame
    }
}

// The one place a `Latest` is taken apart, with every field named: a
// field it gains (what happened since the last take) stops the build
// here, so nothing that is given once is dropped unseen. No frame is
// the shell saying its screen shows what its last frame did.
fn take(shell: &mut dyn EngineShell) -> Option<PaneFrame> {
    let Latest { frame } = shell.latest();
    frame
}
