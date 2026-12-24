use flux_marks::{Fault, MarkError, MarkKind, Nonce, ShellMark, read};

// Reads the marks of a pane whose shell Flux gave a nonce to. A pane
// with none has no reader, and no mark in it is read. It says in the
// log what it could not read, and acts on nothing: whoever feeds the
// screen does (`feed.rs`).
#[derive(Debug)]
pub(crate) struct MarkReader {
    nonce: Nonce,
    // Whether the shell has sent any, broken ones among them.
    sent: bool,
    // A file can hold thousands, so one is said for all of a pane's.
    said_forged: bool,
    // A fault of the script comes back at every prompt, so each kind
    // and fault is said once. There are a few dozen at most.
    said_broken: Vec<(Option<MarkKind>, Fault)>,
}

// A mark of the pane's own shell.
#[derive(Debug)]
pub(crate) enum MarkRead {
    Whole(ShellMark),
    // Its kind, where its letter says one.
    Broken(Option<MarkKind>),
}

impl MarkReader {
    pub(crate) const fn new(nonce: Nonce) -> Self {
        Self {
            nonce,
            sent: false,
            said_forged: false,
            said_broken: Vec::new(),
        }
    }

    // None is an OSC that is no mark of this pane's shell.
    pub(crate) fn osc(&mut self, payload: &[u8]) -> Option<MarkRead> {
        let mark = match read(payload, &self.nonce) {
            Ok(None) => return None,
            Ok(Some(mark)) => MarkRead::Whole(mark),
            Err(MarkError::Forged) => {
                self.forged();
                return None;
            }
            Err(error @ MarkError::Broken { kind, why }) => {
                if !self.said_broken.contains(&(kind, why)) {
                    log::warn!("{error}: {why}: said once a pane");
                    self.said_broken.push((kind, why));
                }
                MarkRead::Broken(kind)
            }
        };
        self.sent = true;
        Some(mark)
    }

    fn forged(&mut self) {
        if !self.said_forged {
            log::debug!(
                "text in a pane makes itself out to be a shell's mark, and is not read as one: said once a pane"
            );
            self.said_forged = true;
        }
    }

    // An `/etc/zshenv` that sets `ZDOTDIR` keeps zsh from Flux's
    // files, and nothing else would say so.
    pub(crate) fn shell_ended(&self) {
        if !self.sent {
            log::debug!("a shell that was given a nonce ended and never sent a mark");
        }
    }
}
