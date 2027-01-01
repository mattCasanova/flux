use std::time::Duration;

// The most the reader feeds the terminal under one hold of the lock,
// so whoever draws waits for no more than this much to be read.
// Alacritty's figure, to start with; step T7 measures.
pub(crate) const STEP_BYTES: usize = 64 * 1024;

// The most of what is typed that may wait to be written to a
// shell's program before more of it is refused. Large against
// anything typed, which a program that reads at all never lets
// pile up; small against memory. A send is refused whole or taken
// whole, so a paste larger than this is still taken as one send,
// when less than this waits.
pub(crate) const MOST_TYPED_BYTES: usize = 1024 * 1024;

// The most of what the screen answers a program that may wait to
// be written to it. Large against the answers a program that reads
// them leaves unread; small against memory, where a program that
// asks without end and reads nothing would else fill it. It is a
// bound of its own, so that a paste still unread costs a program
// no answer, and a flood of questions costs the person no key.
pub(crate) const MOST_ANSWER_BYTES: usize = 1024 * 1024;

// How long a batch a program has begun (mode 2026) is waited on for
// its end before what it has changed is shown anyway: a program may
// begin one and never end it, and the screen is not to stand still
// for that. Alacritty's figure: longer than a redraw takes, shorter
// than a person takes to see that nothing moved.
pub(crate) const BATCH_LIMIT: Duration = Duration::from_millis(150);

// The most of what a program has written that waits between the
// thread that reads its PTY and the reader that feeds the terminal
// (`pump.rs`). Past it the PTY is read no further and the program
// waits. Sixteen of the reader's steps: room for a burst, and small
// against memory.
pub(crate) const MOST_PUMPED: usize = 1024 * 1024;

// How many times the reader looks for more from the pump before it
// waits until there is some. Each is a lock taken and let go, some
// twenty billionths of a second, and all of them are spent once
// each time a program stops writing.
pub(crate) const LOOKS_FOR_MORE: u32 = 2_000;

pub(crate) const PUMP_THREAD: &str = "flux-shell-pump";
pub(crate) const READER_THREAD: &str = "flux-shell-reader";
pub(crate) const WRITER_THREAD: &str = "flux-shell-writer";
