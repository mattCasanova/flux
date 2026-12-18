//! One door each: the files that may do a dangerous thing, by name.
//!
//! Each rule here is a list of words and the files whose shipped
//! code may hold them, with what each does there. Anywhere else the
//! word is a fault. See `docs/architecture-rules.md`, rules 3 and 5.

use crate::known::{self, Found, Known, file, line};
use crate::source::SourceFile;

/// A dangerous thing, the words that give it away, and where it may
/// be done.
struct Door {
    needles: &'static [&'static str],
    /// Whether test code is held to it as well.
    tests_too: bool,
    open: &'static [Known],
}

impl Door {
    /// Every use of the door's words in Flux's code.
    fn found(&self) -> Vec<Found> {
        known::flux_files()
            .flat_map(|file| {
                known::uses(file, self.needles, self.tests_too)
                    .into_iter()
                    .map(|(at, what)| Found::at(file, at, &what))
            })
            .collect()
    }

    fn check(&self, what: &str) {
        let faults = known::faults(&self.found(), self.open);
        assert!(
            faults.is_empty(),
            "{what} only in the files doors.rs names:\n{}",
            faults.join("\n")
        );
    }
}

const PTY: &str = "crates/flux-terminal/src/pty.rs";
const PLATFORM: &str = "crates/flux-app/src/platform.rs";
const SESSION: &str = "crates/flux-app/src/app/session.rs";

const WGPU: Door = Door {
    needles: &[
        "wgpu",
        "wgpu_types",
        "wgpu_core",
        "wgpu_hal",
        "naga",
        "raw_window_handle",
    ],
    tests_too: true,
    open: &[file(
        "crates/flux-renderer/",
        "the renderer is the GPU code",
    )],
};

/// Rule 3. `wgpu` is named only in the renderer, tests included.
#[test]
fn the_gpu_is_named_only_in_the_renderer() {
    WGPU.check("`wgpu`");
}

const WINIT: Door = Door {
    needles: &["winit"],
    tests_too: true,
    open: &[
        file(
            "crates/flux-renderer/",
            "the renderer draws into a winit window",
        ),
        file("crates/flux-app/", "the app owns the window and its events"),
    ],
};

/// Rule 3. `winit` is named only in the renderer and the app, tests
/// included. (Which of the app's files may: `layers.rs`.)
#[test]
fn the_window_is_named_only_in_the_renderer_and_the_app() {
    WINIT.check("`winit`");
}

const UNSAFE: Door = Door {
    needles: &["unsafe"],
    tests_too: false,
    open: &[
        file(
            PTY,
            "libc calls on the PTY's descriptor: size, read, write, termios, kill(0)",
        ),
        file(SESSION, "one `flock` on the session's lock file"),
    ],
};

/// Rule 5. `unsafe` in two files.
#[test]
fn unsafe_is_in_two_files() {
    UNSAFE.check("`unsafe`");
}

const COMMAND: Door = Door {
    needles: &[
        "process::Command",
        "Command::new",
        "process::{",
        "process::*",
        "process as",
        "Command as",
        "CommandBuilder",
    ],
    tests_too: false,
    open: &[
        file(PLATFORM, "opens a link or a file with the system's opener"),
        file(
            "crates/flux-app/build.rs",
            "asks git for the commit, at build time",
        ),
        file(
            PTY,
            "starts the pane's shell on its PTY (`portable_pty::CommandBuilder`)",
        ),
        file(
            "crates/flux-git/src/ask.rs",
            "asks git what changed, for the Changes page: reads only, with a time limit and the repository's own programs turned off",
        ),
    ],
};

/// Rule 5. Another program is started in four files.
#[test]
fn a_program_is_started_in_four_files() {
    COMMAND.check("a program is started (`Command`, `CommandBuilder`)");
}

const THREADS: Door = Door {
    needles: &[
        "thread::spawn",
        "thread::Builder",
        "thread::scope",
        "thread::{",
        "thread::*",
        "thread as",
    ],
    tests_too: false,
    open: &[
        file(PTY, "the PTY's reader, and the wait for the child to end"),
        file(
            PLATFORM,
            "waits for the opener it started, so no zombie is left",
        ),
        file(
            "crates/flux-work/src/pool.rs",
            "the pool's workers: a fixed few, named, joined when the pool is dropped",
        ),
    ],
};

/// Rule 5. A thread is started in three files.
#[test]
fn a_thread_is_started_in_three_files() {
    THREADS.check("a thread is started");
}

const CLOCK: Door = Door {
    needles: &[
        "Instant::now",
        "Instant>::now",
        "Instant::elapsed",
        ".elapsed()",
        "Instant as",
        "time as",
        "time::*",
    ],
    tests_too: false,
    open: &[
        file(
            "crates/flux-app/src/app.rs",
            "`App::now`, the one clock, which tests move",
        ),
        file(
            "crates/flux-work/src/stopwatch.rs",
            "times one piece of work for the log, or for a time limit on a program Flux waits on",
        ),
    ],
};

/// Rule 5. The running clock is read in two files; everything else
/// is handed the time.
#[test]
fn the_clock_is_read_in_two_files() {
    CLOCK.check("the clock is read (`Instant::now`, `.elapsed()`)");
}

const WALL_CLOCK: Door = Door {
    needles: &["SystemTime::now", "SystemTime>::now", "SystemTime as"],
    tests_too: false,
    open: &[
        file(
            "crates/flux-input/src/history.rs",
            "the time a command was run, saved with it",
        ),
        file(
            "crates/flux-app/src/app/typing.rs",
            "how old a file or a branch's last commit is, for the completion menu's card",
        ),
        file(
            "crates/flux-app/src/app/display/history.rs",
            "how long ago a command ran, for the history panel",
        ),
        file(
            "crates/flux-app/src/logging.rs",
            "the time on each line of the log",
        ),
    ],
};

/// Rule 5. The calendar clock is read in four files.
#[test]
fn the_calendar_clock_is_read_in_four_files() {
    WALL_CLOCK.check("`SystemTime::now`");
}

const BLOCK_ON: Door = Door {
    needles: &["block_on", "wait_indefinitely", "PollType::Wait"],
    tests_too: false,
    open: &[
        file(
            "crates/flux-renderer/src/core/gpu.rs",
            "waits for the adapter and the device, once, at startup",
        ),
        file(
            "crates/flux-renderer/src/core/render_pass.rs",
            "waits for the GPU to hand back a captured frame",
        ),
    ],
};

/// Rule 5. Only two files wait on the GPU.
#[test]
fn only_two_files_wait_on_the_gpu() {
    BLOCK_ON.check("a wait with no time limit (`block_on`, `wait_indefinitely`)");
}

/// Where the statement holding the place `at` starts: after the
/// nearest `;`, `{` or `}` before it.
fn statement_start(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or("");
    before.rfind([';', '{', '}']).map_or(0, |cut| cut + 1)
}

/// Every call of `write` or `write_all` on something named for a PTY, in the
/// file's shipped code: `pane.pty.write(…)`, `Pty::write(…)`.
fn pty_writes(file: &SourceFile) -> Vec<Found> {
    let text = file.squeezed.text();
    let mut found: Vec<usize> = [".write(", "::write(", ".write_all(", "::write_all("]
        .iter()
        .flat_map(|call| text.match_indices(call).map(|(at, _)| at))
        .filter(|at| !file.in_tests(*at))
        .filter(|at| {
            let receiver = text.get(statement_start(text, *at)..*at).unwrap_or("");
            receiver.to_ascii_lowercase().contains("pty")
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|at| Found::at(file, at, "a write to a PTY"))
        .collect()
}

/// Rule 5. Bytes reach a pane's shell through `Pane::send` and
/// `Pane::reply` only: no other shipped code calls a PTY's `write`.
#[test]
fn a_pty_is_written_to_only_by_its_pane() {
    let open = [file(
        "crates/flux-mux/src/pane.rs",
        "`Pane::write`, under `send` and `reply`: a failed write is logged once and the pane marked",
    )];
    let found: Vec<Found> = known::flux_files().flat_map(pty_writes).collect();
    let faults = known::faults(&found, &open);
    assert!(
        faults.is_empty(),
        "a PTY is written to only in `Pane` (use `Pane::send` or `Pane::reply`):\n{}",
        faults.join("\n")
    );
}

const MUX_PANE: &str = "crates/flux-mux/src/pane.rs";

const QUIET_DOORS: Door = Door {
    needles: &[".send_setup(", "::send_setup(", ".reply(", "::reply("],
    tests_too: false,
    open: &[
        line(
            MUX_PANE,
            "self.reply(bytes)",
            "`Pane`'s own: every write goes through `reply`, after its door has said what it does",
        ),
        line(
            "crates/flux-app/src/app/initialize.rs",
            "pane.send_setup(",
            "the integration script's `source` line, Flux's own, to each new shell at startup",
        ),
        line(
            "crates/flux-app/src/app/terminal_events.rs",
            "pane.reply(",
            "the terminal's answers to a program's queries",
        ),
        line(
            "crates/flux-git/src/ask.rs",
            "ended.reply(call)",
            "not the pane's: a finished git call made into its reply",
        ),
    ],
};

/// Rule 5. The two doors that write to a pane's shell and tell the
/// terminal nothing of the line a block keeps have one caller each:
/// Flux's setup line at startup, and the terminal's answers. The
/// user's bytes go through `send`, `paste` or `submit`, which say
/// what they do to it. A call is found as a method (`pane.reply(`)
/// or by its path (`Pane::reply(pane, …)`).
#[test]
fn the_quiet_doors_have_one_caller_each() {
    QUIET_DOORS.check("`Pane::send_setup` and `Pane::reply` are called");
}

mod programs;
mod world;

#[cfg(test)]
mod tests;
