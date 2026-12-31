use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use flux_math::{GridSize, PaneHeights, PixelSize, RowsUp};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Facts, Latest, Modes,
    NoClear, Picking, Selecting,
};
use flux_terminal::Terminal;

use crate::fair_lock::{FairLock, Poisoned};
use crate::wakes::Wakes;

// What the reader's thread and the thread that draws both hold of
// one shell. The lock is in here and no guard leaves this file:
// each way in takes it, does one thing and lets it go.
pub(crate) struct Shared {
    terminal: FairLock<Terminal>,
    wakes: Wakes,
    wake: Box<dyn Fn() + Send + Sync>,
    // How many reads of what the program wrote have been fed.
    reads: AtomicU64,
    // The session was dropped: nobody will take another frame, so
    // the reader feeds none.
    stopped: AtomicBool,
    // Whether the lock's holder panicking has been said in the log.
    poisoned: AtomicBool,
}

// What a feed came to, for the reader: what the screen answers the
// program, and the batch the program has open after it, by its
// number (`Terminal::batch`).
pub(crate) struct Fed {
    pub(crate) answers: Vec<u8>,
    pub(crate) batch: Option<u64>,
}

impl Shared {
    pub(crate) fn new(terminal: Terminal, wake: Box<dyn Fn() + Send + Sync>) -> Self {
        Self {
            terminal: FairLock::new(terminal),
            wakes: Wakes::new(),
            wake,
            reads: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
            poisoned: AtomicBool::new(false),
        }
    }

    // One step of the reader: the lock is held for these bytes and
    // no longer, and the wake is called with it let go. What the
    // screen answers the program is given back.
    //
    // New facts are of more than the screen, so a pane nobody sees is
    // woken for them too. They are new until a take gives them, and
    // wakes are merged until one does: so a change is one wake, and what
    // is fed once it is taken is none.
    pub(crate) fn feed(&self, bytes: &[u8]) -> Result<Fed, Poisoned> {
        let (fed, due) = self.fed(bytes)?;
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.wake_if(due);
        Ok(fed)
    }

    // Whether a wake is due is settled under the lock, as `take` settles
    // that none is: a take between the two would have the facts, and be
    // followed by a wake for them.
    //
    // Inside a batch the screen's change is no wake: a take would be
    // given no frame of it. The feed that ends the batch wakes, and
    // one that ends it and begins the next, or the reader when it has
    // waited long enough (`show_batch`).
    fn fed(&self, bytes: &[u8]) -> Result<(Fed, bool), Poisoned> {
        let mut terminal = self.terminal.lock()?;
        let answers = terminal.feed(bytes);
        let batch = terminal.batch();
        let due = if terminal.has_new_facts() {
            self.wakes.happened()
        } else if terminal.holds_frames() {
            false
        } else {
            self.wakes.changed()
        };
        drop(terminal);
        Ok((Fed { answers, batch }, due))
    }

    // The batch the program has open has been waited on long enough:
    // what it has changed so far is shown.
    pub(crate) fn show_batch(&self) -> Result<(), Poisoned> {
        let mut terminal = self.terminal.lock()?;
        terminal.show_batch();
        let due = self.wakes.changed();
        drop(terminal);
        self.wake_if(due);
        Ok(())
    }

    // Said under the lock, so that it comes with a frame: whoever
    // takes learns of the end with all that was fed before it. With
    // the lock poisoned there is nobody to tell, and every take
    // says the shell has ended as it is.
    pub(crate) fn end(&self) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.end();
        }
        self.wake_if(self.wakes.happened());
    }

    pub(crate) fn reads(&self) -> u64 {
        self.reads.load(Ordering::SeqCst)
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
    pub(crate) fn take(&self) -> Latest {
        match self.terminal.lock() {
            Ok(mut terminal) => {
                self.wakes.taken();
                terminal.latest()
            }
            Err(poisoned) => {
                self.wakes.taken();
                if !self.poisoned.swap(true, Ordering::SeqCst) {
                    log::error!("a shell is taken as ended: {poisoned}");
                }
                // An ended shell is sent no key, so what its
                // program asked of the keyboard is read by nobody.
                Latest {
                    frame: None,
                    ended: true,
                    modes: Modes::default(),
                    facts: Facts::NONE,
                    replies: Vec::new(),
                    started: Vec::new(),
                    names: None,
                    copies: Vec::new(),
                }
            }
        }
    }

    // The size the screen really took, which is the one its PTY is
    // to be told.
    pub(crate) fn resize(
        &self,
        size: GridSize,
        heights: PaneHeights,
    ) -> Result<GridSize, Poisoned> {
        let mut terminal = self.terminal.lock()?;
        terminal.resize_in_pane(size, heights);
        Ok(terminal.size())
    }

    // What the screen's PTY is told its pixels are, for the screen to
    // answer a program with.
    pub(crate) fn pixels_are(&self, screen: PixelSize) -> Result<(), Poisoned> {
        self.terminal.lock()?.pixels_are(screen);
        Ok(())
    }

    // The view of the shell's pane goes some rows, under the lock
    // as a new size is told: whoever asked takes the frame after.
    // A lock nobody can be handed again is a shell that has ended,
    // which the take after says: there is no view to move.
    pub(crate) fn scroll(&self, by: RowsUp) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.scroll(by);
        }
    }

    pub(crate) fn rest(&self) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.rest();
        }
    }

    pub(crate) fn select(&self, what: Selecting) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.select(what);
        }
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        self.terminal.lock().ok()?.selected_text()
    }

    pub(crate) fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.terminal.lock().ok()?.block_offers(prompt)
    }

    pub(crate) fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.terminal.lock().ok()?.block_text(prompt, part)
    }

    pub(crate) fn pick(&self, what: Picking) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.pick(what);
        }
    }

    // A lock nobody can be handed again is a shell that has ended, which
    // the take after says.
    pub(crate) fn clear(&self) -> Result<(), NoClear> {
        let mut terminal = self.terminal.lock().map_err(|_ended| NoClear::NoShell)?;
        terminal.clear()
    }

    pub(crate) fn last_ended_block(&self) -> Option<BlockId> {
        self.terminal.lock().ok()?.last_ended_block()
    }

    pub(crate) fn branch_is(&self, told: BranchTold) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.branch_is(told);
        }
    }

    pub(crate) fn changes_are(&self, told: ChangesTold) {
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.changes_are(told);
        }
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
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}
