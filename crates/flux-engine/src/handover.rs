use flux_paneframe::{HiddenBytes, Replied, Reply};
use flux_shell::LineKeys;

// What passes between a pane's box and its shell, and nothing of either: a
// line the box submits, and an ask for what lies on the shell's own line.
// Both are numbered in one run, and the shell replies to each in order, with
// the number of the line it took last (`flux-shell`, `line_keys.rs`).
//
// A line is out until the shell's word settles it, and no other is sent
// meanwhile. Its own reply may be lost, or it may lie behind commands typed
// ahead: so a new prompt is no word of it, and is asked as any prompt is.
// The reply to that says whether the line was taken. Nothing is guessed, as
// a line guessed wrong runs twice or is lost.
//
// The shell keeps what it hands back until a later ask or line says it has
// come. So where a reply is broken, or comes once something else was sent,
// its text is the next one's.
//
// An ask waits until its prompt has been open for a moment, which whoever has
// the clock says: at a prompt with a whole line typed ahead a command starts
// at once, and what is sent then is shown in its output. A line submitted
// sooner has the ask before it, as it would else be all there is on the
// shell's line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Handover {
    // The two keys its shell takes, as the shell said when it was made.
    keys: LineKeys,
    last_sent: u32,
    last_heard: u32,
    // The prompt that opened last, by its number, and the one there is no
    // more to ask at.
    prompt: usize,
    asked_at: Option<usize>,
    // The first ask whose text has not come.
    awaited: Option<u32>,
    out: Option<Submitted>,
}

#[derive(Clone, Copy, Debug)]
struct Submitted {
    number: u32,
    at: usize,
}

// Bytes for the shell, and how things stand once it has them. A shell that
// takes nothing leaves them as they were.
#[derive(Debug)]
pub(crate) struct Sending {
    pub(crate) bytes: Vec<u8>,
    pub(crate) then: Handover,
}

// What the box is to do. It is emptied first.
#[derive(Default)]
pub(crate) struct Came {
    pub(crate) is_taken: bool,
    pub(crate) in_front: String,
}

impl Handover {
    pub(crate) const fn new(keys: LineKeys) -> Self {
        Self {
            keys,
            last_sent: 0,
            last_heard: 0,
            prompt: 0,
            asked_at: None,
            awaited: None,
            out: None,
        }
    }

    // A line is out, and the keys are the program's.
    pub(crate) const fn waits(&self) -> bool {
        self.out.is_some()
    }

    // The prompt that opened last, as each take says. True where it is
    // another.
    pub(crate) const fn is_at(&mut self, prompt: usize) -> bool {
        let changes = self.prompt != prompt;
        self.prompt = prompt;
        changes
    }

    // None goes out behind a line at the line's own prompt, as the command it
    // starts would read it.
    pub(crate) fn is_to_ask(&self) -> bool {
        self.asked_at != Some(self.prompt) && self.out.is_none_or(|line| line.at != self.prompt)
    }

    // What was typed past the box lies on the shell's line, whenever it was
    // asked last.
    pub(crate) const fn is_typed_past(&mut self) {
        self.asked_at = None;
    }

    pub(crate) fn ask(mut self) -> Option<Sending> {
        if !self.is_to_ask() {
            return None;
        }
        self.asked_at = Some(self.prompt);
        let number = self.next();
        let bytes = self.keys.hand_back(number, self.awaited);
        self.awaited = self.awaited.or(Some(number));
        Some(Sending { bytes, then: self })
    }

    pub(crate) fn submit(self, line: &str) -> Sending {
        let Sending {
            mut bytes,
            mut then,
        } = self.ask().unwrap_or(Sending {
            bytes: Vec::new(),
            then: self,
        });
        let number = then.next();
        bytes.extend(then.keys.submit(number, line.as_bytes(), then.awaited));
        then.out = Some(Submitted {
            number,
            at: then.prompt,
        });
        Sending { bytes, then }
    }

    // None is a reply to nothing that was sent, or a second one.
    pub(crate) fn replied(&mut self, reply: &Reply) -> Option<Came> {
        // One with no number came after all that were heard.
        let to = reply.to.unwrap_or(self.last_heard + 1);
        if to <= self.last_heard || to > self.last_sent {
            return None;
        }
        self.last_heard = to;
        let mut came = Came {
            is_taken: self.is_settled_as_taken(to, reply.last),
            in_front: String::new(),
        };
        match &reply.said {
            Replied::Line(line) if to == self.last_sent => {
                self.awaited = None;
                came.in_front = as_text(line);
            }
            // What lies there is a person's.
            Replied::Cut if self.awaited.is_some() => self.asked_at = None,
            Replied::Line(_)
            | Replied::LineTooLong
            | Replied::Taken
            | Replied::Cut
            | Replied::NotAtAPrompt => {}
        }
        Some(came)
    }

    fn is_settled_as_taken(&mut self, to: u32, last_taken: Option<u32>) -> bool {
        let Some(line) = self.out else {
            return false;
        };
        let is_taken = last_taken == Some(line.number);
        if is_taken {
            // It ran what was handed back until then.
            self.awaited = (self.last_sent > line.number).then_some(line.number + 1);
        }
        if is_taken || to >= line.number {
            self.out = None;
        }
        is_taken
    }

    const fn next(&mut self) -> u32 {
        self.last_sent += 1;
        self.last_sent
    }
}

// A shell's line need not be text, and the box's is.
fn as_text(line: &HiddenBytes) -> String {
    let text = String::from_utf8_lossy(line.as_bytes());
    if matches!(text, std::borrow::Cow::Owned(_)) {
        log::warn!(
            "what lay on a shell's line is no text: each byte that is none is shown as a mark"
        );
    }
    text.into_owned()
}
