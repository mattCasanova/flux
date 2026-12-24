use flux_blocks::{BlockId, DrawnPrompt, Ended, HiddenBytes};

// What a shell's own marks tell of it that a frame may never show, as it
// stands at a take. A shell that sends none has none of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    // As the shell said it last: bytes from the root that need be no
    // text, and a folder that may have gone since.
    pub folder: Option<HiddenBytes>,
    // The prompt drawn last. Its folder is the one above unless the
    // shell has said another since, and has yet to draw a prompt there.
    pub prompt: Option<DrawnPrompt>,
    // The command that runs, by its block, as one may have ended and
    // another begun since the last take. Who reads the clock stamps when
    // it was first seen: no shell says when.
    pub running: Option<BlockId>,
    // The last command to end, and how it did. None where none has.
    pub last_ended: Option<Ended>,
}

impl Facts {
    pub const NONE: Self = Self {
        folder: None,
        prompt: None,
        running: None,
        last_ended: None,
    };
}
