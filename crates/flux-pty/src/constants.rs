use std::time::Duration;

pub(crate) const REAPER_THREAD: &str = "flux-pty-reaper";

// How long a program that was hung up has to leave before it is
// killed: a shell saves its history at a hang-up and an editor its
// recovery file, and each must have the time to. The old Flux gave
// 200 ms (its PTY library's figure); a second is still unseen, as
// nothing waits on it but a thread of its own. It is counted in
// tries, so no clock is read.
pub(crate) const GRACE_TRIES: u32 = 20;
pub(crate) const GRACE_STEP: Duration = Duration::from_millis(50);

// What a Mac's kernel answers an open of a new PTY that lost a race:
// another open, anywhere on the machine, took the same one first.
// It is the kernel's own word for "open again" (`EREDRIVEOPEN`),
// which it acts on itself a few times and then hands the program.
// Seen here: 3 opens of 8,000 with 16 threads opening at once. No
// other system has an error below zero.
pub(crate) const OPEN_AGAIN: i32 = -6;
pub(crate) const OPEN_TRIES: u32 = 8;

// How many times more an empty PTY is read before its reader sleeps
// until there is something. Each costs under a microsecond, and all
// of them are spent once each time a program stops writing. Timed
// on a Mac mini (M4) with 25 MB of long lines: 189 ms with none,
// 128 ms with 10, 124 ms with 50, and no less with 1,000.
pub(crate) const LOOKS_AGAIN: u32 = 32;

// How long is waited between two of those looks, in turns of the
// processor's own short wait (`spin_loop`). Two million lines each a write of its own (`seq`), a
// release build: 2,280 ms with one turn between looks, 2,130 with
// 60, 2,100 with 100. With 300 the looks come too far apart for
// long lines, whose 25 MB go from 72 ms to 168.
pub(crate) const PAUSE_BETWEEN_LOOKS: u32 = 60;
