use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use flux_math::GridSize;
use flux_paneframe::Latest;
use flux_terminal::Terminal;

use crate::fair_lock::{FairLock, Poisoned};
use crate::wakes::Wakes;

// What one take of a shell session gives: what its terminal has
// that is new, and whether the shell has ended. Both are read under
// one hold of the lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub latest: Latest,
    // True from the take after the shell's end, and at every take
    // after that one.
    pub ended: bool,
}

// What the reader's thread and the thread that draws both hold of
// one shell. The lock is in here and no guard leaves this file:
// each way in takes it, does one thing and lets it go.
pub(crate) struct Shared {
    terminal: FairLock<Terminal>,
    wakes: Wakes,
    wake: Box<dyn Fn() + Send + Sync>,
    ended: AtomicBool,
    // The session was dropped: nobody will take another frame, so
    // the reader feeds none.
    stopped: AtomicBool,
    // Whether the lock's holder panicking has been said in the log.
    poisoned: AtomicBool,
}

impl Shared {
    pub(crate) fn new(terminal: Terminal, wake: Box<dyn Fn() + Send + Sync>) -> Self {
        Self {
            terminal: FairLock::new(terminal),
            wakes: Wakes::new(),
            wake,
            ended: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            poisoned: AtomicBool::new(false),
        }
    }

    // One step of the reader: the lock is held for these bytes and
    // no longer, and the wake is called with it let go. What the
    // screen answers the program is given back.
    pub(crate) fn feed(&self, bytes: &[u8]) -> Result<Vec<u8>, Poisoned> {
        let answers = self.terminal.lock()?.feed(bytes);
        self.wake_if(self.wakes.changed());
        Ok(answers)
    }

    pub(crate) fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
        self.wake_if(self.wakes.happened());
    }

    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    pub(crate) fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    // What is new since the last take. A lock nobody can be handed
    // again is a shell that has ended: its reader panicked with the
    // screen half-fed, so that screen is not shown, and the shell is
    // said to have ended from here on. It is an error in the log
    // once.
    pub(crate) fn take(&self) -> Shown {
        self.wakes.taken();
        match self.terminal.lock() {
            Ok(mut terminal) => Shown {
                latest: terminal.latest(),
                ended: self.ended.load(Ordering::SeqCst),
            },
            Err(poisoned) => {
                if !self.poisoned.swap(true, Ordering::SeqCst) {
                    log::error!("a shell is taken as ended: {poisoned}");
                }
                Shown {
                    latest: Latest { frame: None },
                    ended: true,
                }
            }
        }
    }

    // The size the screen really took, which is the one its PTY is
    // to be told.
    pub(crate) fn resize(&self, size: GridSize) -> Result<GridSize, Poisoned> {
        let mut terminal = self.terminal.lock()?;
        terminal.resize(size);
        Ok(terminal.size())
    }

    pub(crate) fn show(&self, shown: bool) {
        self.wake_if(self.wakes.show(shown));
    }

    fn wake_if(&self, due: bool) {
        if due {
            (self.wake)();
        }
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared")
            .field("wakes", &self.wakes)
            .field("ended", &self.ended)
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}
