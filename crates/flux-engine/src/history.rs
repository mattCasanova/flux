use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use flux_history::{Entry, History};
use flux_lookup::{Found, HistoryWorker};
use flux_paneframe::HiddenBytes;

// Who has the history on the disk, met at a trait as the branches are, so a
// test reads and writes no file. It is told and asked, and never waits: what
// it finds comes later, as news.
pub trait EngineHistory: fmt::Debug {
    // A command was run in Flux.
    fn keep(&mut self, entry: Entry);
    // Whether other terminals have run more since.
    fn read_again(&mut self);
}

impl EngineHistory for HistoryWorker {
    fn keep(&mut self, entry: Entry) {
        Self::keep(self, entry);
    }

    fn read_again(&mut self) {
        Self::read_again(self);
    }
}

// The one history there is, for every pane, and who has it on the disk.
#[derive(Debug)]
pub(crate) struct SharedHistory {
    known: History,
    on_disk: Box<dyn EngineHistory>,
}

// What the panes have for it since they were last asked.
#[derive(Debug, Default)]
pub(crate) struct ForHistory {
    // The lines of commands their shells said they started.
    pub(crate) started: Vec<HiddenBytes>,
    pub(crate) walk_began: bool,
}

impl SharedHistory {
    pub(crate) const fn new(on_disk: Box<dyn EngineHistory>) -> Self {
        Self {
            known: History::new(),
            on_disk,
        }
    }

    pub(crate) const fn known(&self) -> &History {
        &self.known
    }

    // Nobody who walks through it is moved, and so nothing drawn changes.
    pub(crate) fn hear(&mut self, found: Found) {
        match found {
            Found::Before(older) => self.known.put_before(older),
            Found::New(newer) => self.known.put_after(newer),
        }
    }

    pub(crate) fn read_again(&mut self) {
        self.on_disk.read_again();
    }

    // What ran is noted before the shell's file is read again, as that may
    // have it by then.
    pub(crate) fn take_in(&mut self, asked: &ForHistory, date: SystemTime) {
        for line in &asked.started {
            if let Some(entry) = Entry::of(line.as_bytes().to_vec(), seconds(date)) {
                self.known.put_after(vec![entry.clone()]);
                self.on_disk.keep(entry);
            }
        }
        if asked.walk_began {
            self.read_again();
        }
    }
}

pub(crate) fn seconds(date: SystemTime) -> Option<u64> {
    match date.duration_since(UNIX_EPOCH) {
        Ok(since) => Some(since.as_secs()),
        Err(error) => {
            log::error!(
                "the clock is set before 1970, and what turns on the day goes without it: {error}"
            );
            None
        }
    }
}
