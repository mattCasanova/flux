use std::fmt;
use std::path::Path;

use flux_math::GridSize;
use flux_mux::PaneId;
use flux_paneframe::Latest;

// What the engine asks of one running shell, and no more: a trait,
// as the window and the renderer are, so the engine's own rules are
// tested with a stand-in that notes what it was asked.
pub trait EngineShell: fmt::Debug {
    // How many columns and rows it has from now on.
    fn resize(&mut self, size: GridSize);
    // What is new of it since the last take. It is taken, not
    // read: what happened since then is to come with the frame,
    // once. There is a frame at the first take and at the take
    // after a new size. At any other there may be none, which says
    // the screen shows what the last frame given did.
    fn latest(&mut self) -> Latest;
}

// What a new shell needs to start: which pane it is for, the folder
// to start in, if the pane has one, and its first size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellStart<'a> {
    pub pane: PaneId,
    pub folder: Option<&'a Path>,
    pub size: GridSize,
}

// Who makes the shell for a new pane. The state is handed one when
// it is made, so a test hands it one that makes stand-ins.
pub trait MakeShell: fmt::Debug {
    fn make(&mut self, start: ShellStart<'_>) -> Box<dyn EngineShell>;
}
