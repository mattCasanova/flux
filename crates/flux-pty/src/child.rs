use std::process::Child;
use std::thread;

use rustix::process::{Pid, Signal, kill_process};

use crate::constants::{GRACE_STEP, GRACE_TRIES, REAPER_THREAD};

// Ends a program whose PTY is gone, as the old Flux did: a hang-up,
// and a kill for one that will not leave. Whoever calls this is
// drawing, so it waits on nothing: the signal is one call that
// never blocks, and the waiting is a thread's of its own, which
// nobody joins.
//
// The signal goes to the program alone, the leader of its session,
// as the system's own hang-up does: a shell passes it on to its
// jobs, and those it leaves are hung up by the system when the
// leader ends.
pub(crate) fn hang_up(child: Child) {
    if let Err(error) = kill_process(Pid::from_child(&child), Signal::HUP) {
        // A program that changed its user (a shell become root)
        // takes no signal from Flux; it is still waited for.
        log::warn!("a PTY's program was not sent the hang-up: {error}");
    }
    let reaper = thread::Builder::new()
        .name(REAPER_THREAD.to_owned())
        .spawn(move || reap(child));
    if let Err(error) = reaper {
        log::error!(
            "no thread to wait for a PTY's program: it was hung up, and is not waited for or killed: {error}"
        );
    }
}

// A program that has ended is kept by the system until it is waited
// for, and its process id with it.
fn reap(mut child: Child) {
    for _ in 0..GRACE_TRIES {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => thread::sleep(GRACE_STEP),
            Err(error) => {
                log::error!("a PTY's program could not be waited for: {error}");
                return;
            }
        }
    }
    if let Err(error) = child.kill() {
        log::warn!("a PTY's program ignored the hang-up and could not be killed: {error}");
    }
    if let Err(error) = child.wait() {
        log::error!("a PTY's program could not be waited for: {error}");
    }
}
