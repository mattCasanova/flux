use flux_screenbuffer::Batch;

const BEGIN: &[u8] = b"\x1b[?2026h";
const END: &[u8] = b"\x1b[?2026l";

// A program's batches (mode 2026): changes to the screen that it asks
// to have shown as one. It says where each begins and ends. What it
// writes between the two is read as ever, and no frame is made of it
// until the end, so a person sees the screen before the batch and
// then the screen after it, and never the one half made.
//
// A terminal reads no clock, so one that is never ended is held here
// for ever: whoever feeds the terminal says when it has waited long
// enough (`let_go`).
//
// A program that writes one batch after another faster than they are
// read leaves no read that ends between two of them: there is always
// one open. So a frame is made at a batch's end, inside the feed,
// where another begins behind it (`cut`, `Terminal::feed`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Batches {
    // How many have begun: the open one is the last of them.
    begun: u64,
    open: bool,
}

impl Batches {
    // A begin inside a batch is no new one: were it, a program that
    // said "begin" again and again and never "end" would be held
    // past any wait.
    pub(crate) const fn told(&mut self, batch: Batch) {
        match batch {
            Batch::Began if self.open => {}
            Batch::Began => {
                self.begun += 1;
                self.open = true;
            }
            Batch::Ended => self.open = false,
        }
    }

    // The open one is held no longer, and what it has changed so far
    // may be shown. The next to begin is held as any is.
    pub(crate) const fn let_go(&mut self) {
        self.open = false;
    }

    // The batch that is open, by its number among all that began.
    pub(crate) const fn open(self) -> Option<u64> {
        if self.open { Some(self.begun) } else { None }
    }
}

// Where, in what is about to be fed inside a batch, the batch looks
// to end with another begun behind it: just past the end's last
// byte. None where the read ends with no batch open, as a frame is
// made after it then anyway.
//
// It is a guess at where to stop and look, from the two marks as
// they are most often written, and no more: whether a batch is open
// is the screen's to say, once it has been fed that far. A mark this
// misses (one cut in two by a read, or written with other modes) is
// a frame not made here, and the batch after it is found.
pub(crate) fn cut(bytes: &[u8]) -> Option<usize> {
    let end = find(bytes, END)? + END.len();
    find(bytes.get(end..)?, BEGIN).map(|_| end)
}

fn find(bytes: &[u8], mark: &[u8]) -> Option<usize> {
    bytes.windows(mark.len()).position(|window| window == mark)
}
