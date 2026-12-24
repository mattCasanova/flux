use flux_blocks::{BlockId, DrawnPrompt, Ended, HiddenBytes, Runs};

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
    // Whether a line may be typed at it: it is drawn, its shell has taken no
    // line there that it said so of, nothing runs, and the main screen is in
    // front. One typed ahead is not said to be taken until its command
    // starts, or it goes on at a second prompt.
    pub prompt_is_open: bool,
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
}

impl Facts {
    pub const NONE: Self = Self {
        folder: None,
        prompt: None,
        prompt_is_open: false,
        running: None,
        last_ended: None,
        last_failed: None,
    };
}
