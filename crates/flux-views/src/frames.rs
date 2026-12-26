use std::collections::HashMap;
use std::fmt;
use std::hash::BuildHasher;
use std::time::Instant;

use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;

use crate::foot::FootSays;
use crate::input_box::{InputBox, Painted};
use crate::menu::OpenMenu;
use crate::row_says::RowSays;
use crate::settings_page::PageShown;

// What each pane's shell shows, by the pane's id, and what a tab's shells
// do, for its row: all the views ask of whoever keeps the shells, as
// `Measure` is all they ask of the renderer. A pane there is nothing for
// is drawn empty. Whether that should ever be is its keeper's to know, and
// to say: a view is built for one draw and could only say it at every one.
pub trait Frames: fmt::Debug {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame>;
    // What is typed at a pane's foot, where its frame has room for it.
    fn input_box(&self, pane: PaneId) -> Option<BoxShown<'_>>;
    // The menu that is open over it.
    fn menu(&self, pane: PaneId) -> Option<BoxMenu<'_>>;
    // When the command that runs in a pane was first seen to. A shell
    // does not say, so it is no part of its frame.
    fn running_since(&self, pane: PaneId) -> Option<Instant>;
    // Asked once a row at each draw.
    fn row(&self, tab: &Tab) -> RowSays;
    // What the strip at the window's foot says of a pane.
    fn foot(&self, pane: PaneId) -> FootSays;
    // The settings page, where that is what a pane holds and no shell.
    fn page(&self, pane: PaneId) -> Option<PageShown<'_>>;
}

// A pane's box and how its keeper has it drawn.
#[derive(Clone, Copy, Debug)]
pub struct BoxShown<'a> {
    pub input_box: &'a InputBox,
    // Whether what is typed in the pane goes to it, and not to the shell's
    // program: then it has a caret.
    pub has_keys: bool,
    // A moment after it has lost them, so that a quick command changes no
    // color.
    pub is_dim: bool,
    // What the parts of its text are, first to last.
    pub painted: &'a [Painted],
    // What a key would put after its text, drawn there.
    pub offered: Option<&'a str>,
}

// A menu open over a pane's box.
#[derive(Clone, Copy, Debug)]
pub struct BoxMenu<'a> {
    pub open: OpenMenu<'a>,
    pub at: MenuStands,
}

// What it is clear of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuStands {
    // The word that starts at this byte of the box's text, its left edge there.
    AtTheWord(usize),
    OverTheBox,
}

// Frames made by hand, as a test's are.
impl<S: BuildHasher> Frames for HashMap<PaneId, PaneFrame, S> {
    fn frame(&self, pane: PaneId) -> Option<&PaneFrame> {
        self.get(&pane)
    }

    // As its frame's room has it, and empty.
    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        None
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        None
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    // A frame says nothing of its tab.
    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
    }

    // Nor of where its shell is.
    fn foot(&self, _: PaneId) -> FootSays {
        FootSays::default()
    }

    fn page(&self, _: PaneId) -> Option<PageShown<'_>> {
        None
    }
}
