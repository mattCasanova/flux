use std::fmt;
use std::mem;
use std::time::Instant;

use flux_mux::PaneId;
use flux_paneframe::ClipboardAsk;

use crate::clipboard::EngineClipboard;
use crate::constants::{COPY_WINDOW, REFUSAL_SAID_EVERY};

// What the programs of one pane ask of the clipboard (OSC 52), and what
// becomes of it, as in the old Flux.
//
// A read is refused whatever the settings say, and nothing is written back
// to the program: what is on the clipboard is the person's, and Flux hands
// it to no program. A write is let through where `[terminal] osc52_write`
// says so.
//
// A program can ask ten thousand times a second. Every write but the last
// would be replaced at once, so the first is carried out as it comes, and
// for a window after it the pane's later writes wait: only the last is
// kept, and is carried out when the window ends. No write that would have
// stayed on the clipboard is lost, and the clipboard is written at most
// once a window for each pane.
//
// A refusal is logged the first time for its reason in a pane, and then
// every thousandth. No line says what was to be copied, or how much.
#[derive(Debug)]
pub(crate) struct ProgramCopies {
    pane: PaneId,
    // Until the next keep, which has the moment and the settings.
    asked: Vec<ClipboardAsk>,
    // A write is carried out as it comes only from this moment on.
    waits_until: Option<Instant>,
    // The last write that came inside the window.
    held: Option<Write>,
    refused: Refused,
    // A pane whose shell has ended has no later moment to write in.
    ended: bool,
}

#[derive(Debug, Default)]
struct Refused {
    reads: u64,
    unreadable: u64,
    writes_off: u64,
    too_long: u64,
}

struct Write {
    text: String,
    // How many writes it is the last of, itself counted.
    writes: usize,
}

impl fmt::Debug for Write {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Write(the last of {})", self.writes)
    }
}

// A write to carry out.
#[derive(Debug)]
pub(crate) struct ProgramCopy {
    pane: PaneId,
    write: Write,
}

impl ProgramCopies {
    pub(crate) const fn new(pane: PaneId) -> Self {
        Self {
            pane,
            asked: Vec::new(),
            waits_until: None,
            held: None,
            refused: Refused {
                reads: 0,
                unreadable: 0,
                writes_off: 0,
                too_long: 0,
            },
            ended: false,
        }
    }

    pub(crate) fn asked(&mut self, asks: Vec<ClipboardAsk>) {
        self.asked.extend(asks);
    }

    pub(crate) const fn shell_ended(&mut self) {
        self.ended = true;
    }

    // What is to be written at `now`: the last write asked for since the
    // last look, where no window is open, or the one that waited out its
    // window. `allowed` is the setting as it is now: a write that waited
    // while it was turned off is refused, as one asked for now would be.
    pub(crate) fn due(&mut self, allowed: bool, now: Instant) -> Option<ProgramCopy> {
        let (mut last, mut writes) = (None, 0);
        for ask in mem::take(&mut self.asked) {
            match self.let_through(ask, allowed) {
                Let::Text(text) => {
                    writes += 1;
                    last = Some(text);
                }
                Let::Counted => writes += 1,
                Let::Refused => {}
            }
        }
        let due = match last {
            Some(text) => self.wrote(Write { text, writes }, now),
            None => self.waited(allowed, now),
        };
        let write = if self.ended {
            due.or_else(|| self.held.take())
        } else {
            due
        };
        write.map(|write| ProgramCopy {
            pane: self.pane,
            write,
        })
    }

    // When the write that waits is to be carried out.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.held.as_ref().and(self.waits_until)
    }

    // The write to carry out at once, where no window is open: one opens.
    // Inside a window it is kept in place of the one already waiting, and
    // stands for that one's writes too.
    fn wrote(&mut self, mut write: Write, now: Instant) -> Option<Write> {
        if let Some(earlier) = self.held.take() {
            write.writes += earlier.writes;
        }
        if self.waits_until.is_some_and(|until| now < until) {
            self.held = Some(write);
            return None;
        }
        self.waits_until = Some(now + COPY_WINDOW);
        Some(write)
    }

    // The write that waited, where its window has ended: a new one opens
    // behind it.
    fn waited(&mut self, allowed: bool, now: Instant) -> Option<Write> {
        if self.deadline().is_none_or(|at| now < at) {
            return None;
        }
        self.waits_until = Some(now + COPY_WINDOW);
        let write = self.held.take()?;
        match self.let_through(ClipboardAsk::Write(write.text), allowed) {
            Let::Text(text) => Some(Write { text, ..write }),
            Let::Counted | Let::Refused => None,
        }
    }

    // Anything but a write that is let through is refused here, counted for
    // the pane, and said in the log when it is worth saying.
    fn let_through(&mut self, ask: ClipboardAsk, allowed: bool) -> Let {
        let pane = self.pane;
        let refused = &mut self.refused;
        match ask {
            ClipboardAsk::Read => {
                if let Some(count) = worth_saying(&mut refused.reads) {
                    log::info!(
                        "{pane:?}: a program asked to read the clipboard (OSC 52) and was refused: Flux hands the clipboard to no program. {count}"
                    );
                }
            }
            // A fault in the program whatever the setting: said before the
            // setting is looked at.
            ClipboardAsk::Unreadable(why) => {
                if let Some(count) = worth_saying(&mut refused.unreadable) {
                    log::warn!(
                        "{pane:?}: a program asked to write the clipboard (OSC 52) and was refused: {why}. {count}"
                    );
                }
            }
            ClipboardAsk::Write(_) | ClipboardAsk::Replaced | ClipboardAsk::TooLong if !allowed => {
                if let Some(count) = worth_saying(&mut refused.writes_off) {
                    log::info!(
                        "{pane:?}: a program asked to write the clipboard (OSC 52) and was refused: `[terminal] osc52_write` is off. {count}"
                    );
                }
            }
            ClipboardAsk::TooLong => {
                if let Some(count) = worth_saying(&mut refused.too_long) {
                    log::warn!(
                        "{pane:?}: a program asked to write the clipboard (OSC 52) and was refused: its text is longer than Flux takes. {count}"
                    );
                }
            }
            ClipboardAsk::Replaced => return Let::Counted,
            ClipboardAsk::Write(text) => return Let::Text(text),
        }
        Let::Refused
    }
}

enum Let {
    Text(String),
    // A write whose text a later one took the place of.
    Counted,
    Refused,
}

// One more refusal. The words where the log is to say it: the first, and
// each thousandth.
fn worth_saying(count: &mut u64) -> Option<String> {
    *count += 1;
    (*count == 1 || count.is_multiple_of(REFUSAL_SAID_EVERY)).then(|| {
        format!(
            "Refusal {count} of this kind in the pane; the first and every {REFUSAL_SAID_EVERY}th are logged"
        )
    })
}

// Through the same clipboard every copy goes through. It is noted in the
// log once the clipboard has the text, and never before.
pub(crate) fn carry_out(copy: ProgramCopy, clipboard: &mut dyn EngineClipboard) {
    let ProgramCopy {
        pane,
        write: Write { text, writes },
    } = copy;
    if let Err(unwritten) = clipboard.write(text) {
        log::warn!(
            "{pane:?}: a program asked to write the clipboard (OSC 52), and the clipboard did not take it: {}",
            flux_log::chain(&unwritten)
        );
        return;
    }
    if writes == 1 {
        log::info!("{pane:?}: a program wrote the clipboard (OSC 52)");
    } else {
        log::info!(
            "{pane:?}: a program wrote the clipboard (OSC 52): the last of {writes} writes, in place of the {} before it",
            writes - 1
        );
    }
}
