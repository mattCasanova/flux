use std::error::Error as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use flux_math::{RowsUp, TerminalSize};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Latest, NoClear, Picking,
    Selecting,
};
use flux_pty::{Pty, Start, Started};
use flux_shell::{Launch, LineKeys};
use flux_terminal::{Terminal, TerminalSetup};

use crate::constants::{MOST_ANSWER_BYTES, MOST_TYPED_BYTES, READER_THREAD};
use crate::error::{ResizeError, StartError};
use crate::outbox::{Most, Outbox, Sent};
use crate::pump::Pumped;
use crate::reader::read;
use crate::shared::Shared;
use crate::told::{Told, screen_pixels};

// One running shell: a terminal behind a lock, a thread that reads
// the shell's PTY (`pump.rs`), a thread that feeds the terminal what
// was read, and a thread that writes to the PTY.
// Whoever holds one is drawing, so nothing here waits on the shell:
// each call takes the lock for one thing, and the reader holds it
// for one step of bytes at a time and hands it over fairly.
//
// Dropping it hangs the shell up. No thread is joined: the reader
// reads on to the shell's own end, and the writer ends with it.
#[derive(Debug)]
pub struct ShellSession {
    shared: Arc<Shared>,
    pty: Pty,
    outbox: Outbox,
    told: Told,
    keys: LineKeys,
    // Whether the log has it that the PTY would not say how its program
    // reads keys.
    modes_refused: AtomicBool,
}

impl ShellSession {
    // `wake` says there is something new to take. It is called on
    // the reader's thread, between two of its steps, and by `show`
    // on its caller's own thread, so it must only post to the loop
    // and return. A wake is answered by a take (`latest`), whether
    // or not the pane is shown: no other wake comes until one is.
    //
    // The folder is checked and the program forked here, on the
    // caller's thread, which is the one that draws: neither waits
    // on the program.
    //
    // The terminal is told the cells of `size` and its pane's heights,
    // and no more. The PTY is told the cells the screen took, and a
    // cell's pixels as they are in `size`: never a height.
    //
    // `setup` is what the shell's terminal is made with: the colors
    // its program is answered with when it asks what a color is,
    // and how many lines it keeps of what has left its screen's
    // top. Nothing changes either while a shell runs.
    pub fn start<W>(
        launch: &Launch,
        size: TerminalSize,
        setup: TerminalSetup,
        wake: W,
    ) -> Result<Self, StartError>
    where
        W: Fn() + Send + Sync + 'static,
    {
        // Every field by name: one `Launch` gains stops the build
        // here, and is not started without.
        let Launch {
            program,
            arg0,
            arguments,
            set,
            unset,
            folder,
            keys,
        } = launch;
        let mut terminal = Terminal::in_pane(size.grid, size.heights, setup);
        let took = terminal.size();
        let mut told = Told::default();
        let pty_size = told.size(took, size.cell_pixels);
        terminal.pixels_are(screen_pixels(pty_size));
        let Started {
            pty,
            reader,
            writer,
        } = flux_pty::start(&Start {
            program,
            arg0: arg0.as_deref(),
            arguments,
            unset,
            set,
            folder: folder.as_deref(),
            size: pty_size,
        })
        .map_err(StartError::from_pty)?;
        let shared = Arc::new(Shared::new(terminal, Box::new(wake)));
        let most = Most {
            typed: MOST_TYPED_BYTES,
            answers: MOST_ANSWER_BYTES,
        };
        let outbox = Outbox::start(writer, most).map_err(StartError::NoThread)?;
        let reader = Pumped::start(reader).map_err(StartError::NoThread)?;
        thread::Builder::new()
            .name(READER_THREAD.to_owned())
            .spawn({
                let (shared, outbox) = (Arc::clone(&shared), outbox.clone());
                move || read(reader, &shared, |answers| outbox.answer(answers))
            })
            .map_err(StartError::NoThread)?;
        log::info!(
            "a shell started: {}{}, {} by {}, each cell {} by {} pixels",
            program.display(),
            arg0.as_ref()
                .map_or_else(String::new, |arg0| format!(" as {}", arg0.display())),
            took.columns,
            took.rows,
            size.cell_pixels.width,
            size.cell_pixels.height
        );
        Ok(Self {
            shared,
            pty,
            outbox,
            told,
            keys: *keys,
            modes_refused: AtomicBool::new(false),
        })
    }

    // The screen first, then the PTY, and the PTY is told the size
    // the screen really took: a program draws for the size it is
    // told, and must never be told one its screen does not have.
    // The cells and a cell's pixels reach the PTY in one telling,
    // so the program is sent one signal for both. The terminal is
    // told the cells and its pane's heights, and takes those it was
    // last told as nothing new: a size that differs from the last
    // in a cell's pixels alone leaves the screen alone, and the
    // take after it gives no frame for it. One that differs in the
    // heights alone (a room dragged by a point) may be a new frame,
    // and the PTY is told the size it has, which the system signals
    // to nobody. One holder is meant:
    // two sizes told at once could reach the PTY out of order.
    //
    // The screen is told the pixels the PTY is about to be, so a
    // program that asks the terminal its size in pixels is answered
    // what the system would say. It is told before the PTY: the
    // signal a program asks again at comes after both.
    pub fn resize(&mut self, size: TerminalSize) -> Result<(), ResizeError> {
        let took = self
            .shared
            .resize(size.grid, size.heights)
            .map_err(|_poisoned| ResizeError::Stopped)?;
        let pty_size = self.told.size(took, size.cell_pixels);
        self.shared
            .pixels_are(screen_pixels(pty_size))
            .map_err(|_poisoned| ResizeError::Stopped)?;
        self.pty.resize(pty_size).map_err(ResizeError::Pty)
    }

    // What is new since the last take, whether the shell has ended
    // among it. It is the answer to a wake, and whoever takes keeps
    // the frame, shown or not: a take while the pane is hidden has
    // seen what changed, and showing the pane again brings no other.
    #[must_use = "what is new is given once"]
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: a frame is given once, to whoever holds the session"
    )]
    pub fn latest(&mut self) -> Latest {
        self.shared.take()
    }

    // Whether its pane is on screen. One that is not wakes the loop
    // only for what happens (its shell's end, new facts of it), not for
    // each read.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: whether a pane is shown is one caller's to say"
    )]
    pub fn show(&mut self, shown: bool) {
        self.shared.show(shown);
    }

    // Its pane's view goes some rows through what its program
    // wrote: up, toward older lines, where `by` is more than none.
    // It waits for the lock as a new size does, for one step of
    // the reader at most. The take after it gives the frame, where
    // the view moved.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: where a pane's view is is one caller's to say"
    )]
    pub fn scroll(&mut self, by: RowsUp) {
        self.shared.scroll(by);
    }

    // The view is put back at rest, where it follows what the
    // program writes.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: where a pane's view is is one caller's to say"
    )]
    pub fn rest(&mut self) {
        self.shared.rest();
    }

    // What a person selects of what its pane shows, and its text. The take
    // after gives the frame, where that changed.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: what is selected is one caller's to say"
    )]
    pub fn select(&mut self, what: Selecting) {
        self.shared.select(what);
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        self.shared.selected_text()
    }

    // What the block of one of its prompts has to copy, and a part of its
    // text: read as they are now, with what is on the screen still. None
    // where the prompt has gone.
    #[must_use]
    pub fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.shared.block_offers(prompt)
    }

    #[must_use]
    pub fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.shared.block_text(prompt, part)
    }

    // The block a person picks out of its pane's, or steps to, and the
    // newest whose command has ended. The take after a pick gives the
    // frame, where that changed.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: which block is picked is one caller's to say"
    )]
    pub fn pick(&mut self, what: Picking) {
        self.shared.pick(what);
    }

    // The pane's own clear, down to its shell's prompt, which is sent
    // nothing. The take after gives a frame. Why not, where nothing is
    // cleared.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: what its pane keeps is one caller's to clear"
    )]
    pub fn clear(&mut self) -> Result<(), NoClear> {
        self.shared.clear()
    }

    #[must_use]
    pub fn last_ended_block(&self) -> Option<BlockId> {
        self.shared.last_ended_block()
    }

    // How many reads of what its program wrote there have been: a number
    // that only grows, for whoever asks whether it wrote since they last
    // asked, shown or not. No lock is taken and nobody is woken.
    #[must_use]
    pub fn reads(&self) -> u64 {
        self.shared.reads()
    }

    // Whether the program in front reads keys as they are pressed
    // (`Pty::reads_keys`). Where the system will not say, it is taken not
    // to, as a program that only runs: a warning in the log, once.
    #[must_use]
    pub fn reads_keys(&self) -> bool {
        self.keys_said(self.pty.reads_keys())
    }

    // The two keys its shell takes a line by, as what started it said.
    #[must_use]
    pub const fn line_keys(&self) -> LineKeys {
        self.keys
    }

    // Whether the program reads a line and echoes nothing
    // (`Pty::asks_for_a_line`). Where the system will not say, it is
    // taken not to, as `reads_keys` is.
    #[must_use]
    pub fn asks_for_a_line(&self) -> bool {
        self.keys_said(self.pty.asks_for_a_line())
    }

    fn keys_said(&self, said: Result<bool, flux_pty::ModesError>) -> bool {
        match said {
            Ok(said) => said,
            Err(error) => {
                if !self.modes_refused.swap(true, Ordering::SeqCst) {
                    // Whole, by hand: this crate has no `flux-log`.
                    let cause = error.source();
                    let cause = cause.map_or_else(String::new, |cause| format!(": {cause}"));
                    log::warn!("a shell's program is taken not to read keys: {error}{cause}");
                }
                false
            }
        }
    }

    // The branch one of its prompts was drawn on, for the prompt's header.
    // It wakes nobody: whoever tells it takes after.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: whoever tells it takes the frame that shows it"
    )]
    pub fn branch_is(&mut self, told: BranchTold) {
        self.shared.branch_is(told);
    }

    // What git said is changed where one of its prompts was drawn, for the
    // prompt's header. It wakes nobody either.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "one holder is meant: whoever tells it takes the frame that shows it"
    )]
    pub fn changes_are(&mut self, told: ChangesTold) {
        self.shared.changes_are(told);
    }

    // What is typed to the shell. It is queued and written by a
    // thread of its own, so this never waits. The queue keeps what
    // is sent in order whoever sends, so this alone asks for no
    // `&mut`. While too much of what was typed waits for a program
    // that is not reading, what is sent is dropped, whole, and that
    // is a warning in the log. What became of the send is said, for
    // whoever has more to say of it than the log does: a paste
    // refused is told to the person.
    #[must_use]
    pub fn send(&self, bytes: Vec<u8>) -> Sent {
        self.outbox.typed(bytes)
    }
}

impl Drop for ShellSession {
    fn drop(&mut self) {
        self.shared.stop();
    }
}
