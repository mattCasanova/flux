use flux_blocks::{BlockId, DrawnPrompt, Ended, HiddenBytes, Runs};

// What a shell's own marks tell of it that a frame may never show, as it
// stands at a take. A shell that sends none has none of these but how
// often its bell rang.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    // As the shell said it last: bytes from the root that need be no
    // text, and a folder that may have gone since.
    pub folder: Option<HiddenBytes>,
    // The prompt drawn last. Its folder is the one above unless the
    // shell has said another since, and has yet to draw a prompt there.
    pub prompt: Option<DrawnPrompt>,
    // Whether keys go to the box at the pane's foot, and a line in it to the
    // shell. The frame's box stands open just then, in the same take, and is
    // for whoever draws; this is there with no frame too. Never where no box
    // is in view. From a marked shell's first frame until its first prompt,
    // as at a prompt that waits. A line typed ahead does not close it until
    // its command starts, or it goes on at a second prompt.
    pub box_is_open: bool,
    // How many prompts have been open, the last of them still or no more. No
    // block says that: two have one where nothing was written between them.
    pub prompts_opened: usize,
    // The command that runs, its line, its title and its block, as one may
    // have ended and another begun since the last take. Who reads the
    // clock stamps when it was first seen: no shell says when.
    pub running: Option<Runs>,
    // The last command to end, and how it did. None where none has.
    pub last_ended: Option<Ended>,
    // The last to end with a code other than 0. It is the one above where
    // that one failed. Else it is an earlier one, which may have ended since
    // the last take too, with only this to say so.
    pub last_failed: Option<BlockId>,
    // What the command that runs says it is doing, where it says: the
    // most pressing of what it said last.
    pub says: Option<ProgramSays>,
    // How far it says its work has got, where it says.
    pub progress: Option<Progress>,
    // Its own line of what it is doing, where it gives one with what it
    // says: a program's text, for a person to read and nothing else.
    pub doing: Option<HiddenBytes>,
    // How many times a program here has rung the bell. It only grows.
    pub rang: u64,
    // How many notices programs here have put up, which only grows too,
    // and the last of them.
    pub noticed: u64,
    pub notice: Option<ProgramNotice>,
}

// A notice a program put up for the person (iTerm's `OSC 9`, rxvt's
// `OSC 777;notify`): one line of plain text, and before it a title where
// it gave one. A program's words, which a debug print leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramNotice {
    pub title: Option<HiddenBytes>,
    pub body: HiddenBytes,
}

// How far a program says its work has got, and how that work stands:
// ConEmu's progress report (`OSC 9;4`), or the percent a status report
// gives. With no part done named, it is at work and cannot say how far.
//
// In the order of how much one wants the person, the weakest first, which
// is the only place that says which of a tab's panes its row shows: one
// that has failed, then one paused, then the one that has got furthest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Progress {
    pub stands: Stands,
    // Of a hundred, and never more.
    pub done: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stands {
    Going,
    Paused,
    Failed,
}

// What a program says it is doing (the Program Status Protocol), in the
// order of how much it wants the person: nothing going on, finished,
// stopped on a failure, at work, stopped for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProgramSays {
    Idle,
    Done,
    Error,
    Working,
    Blocked,
}

impl Facts {
    pub const NONE: Self = Self {
        folder: None,
        prompt: None,
        box_is_open: false,
        prompts_opened: 0,
        running: None,
        last_ended: None,
        last_failed: None,
        says: None,
        progress: None,
        doing: None,
        rang: 0,
        noticed: 0,
        notice: None,
    };
}
