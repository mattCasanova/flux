//! What each action does with a surface in focus: it runs as ever, or
//! it acts on a shell or its prompt, which a surface has not, and
//! does nothing.

use crate::keys::{Action, Area, blocks, edit, panes};

/// What an action does while a surface has the focus.
pub(in crate::app) enum OnSurface {
    /// It runs as ever: it acts on tabs, groups, the window, or the
    /// focused leaf of either kind (close, zoom, move the focus). A
    /// split splits the shell in front; a copy finds no terminal and
    /// declines.
    Runs,
    /// It acts on a shell's prompt or its output, and the surface has
    /// neither: nothing happens, however it was asked for.
    HasNothingToActOn,
}

/// What `action` does with a surface in focus. Every action of the
/// categories that act on panes, blocks and the prompt is named, so a
/// new one must be decided here; tabs, groups and the window never act
/// on a pane, and scrolling always does: a surface scrolls nothing yet.
pub(in crate::app) const fn on_surface(action: Action) -> OnSurface {
    match action.area() {
        Area::Tabs(_) | Area::Groups(_) | Area::View(_) => OnSurface::Runs,
        Area::Panes(own) => match own {
            panes::Action::SplitRight
            | panes::Action::SplitDown
            | panes::Action::ClosePane
            | panes::Action::ZoomPane
            | panes::Action::FocusPaneLeft
            | panes::Action::FocusPaneRight
            | panes::Action::FocusPaneUp
            | panes::Action::FocusPaneDown => OnSurface::Runs,
        },
        Area::Blocks(own) => match own {
            blocks::Action::CopyBlockOutput => OnSurface::Runs,
            blocks::Action::PrevBlock
            | blocks::Action::NextBlock
            | blocks::Action::ClearPane
            | blocks::Action::RerunBlock => OnSurface::HasNothingToActOn,
        },
        Area::Edit(own) => match own {
            edit::Action::Copy => OnSurface::Runs,
            edit::Action::Paste | edit::Action::Undo | edit::Action::Redo | edit::Action::Find => {
                OnSurface::HasNothingToActOn
            }
        },
        Area::Scroll(_) => OnSurface::HasNothingToActOn,
    }
}
