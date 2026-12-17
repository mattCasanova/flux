//! End-to-end check of the semantic stream against a real `zsh`.
//!
//! The unit tests in `state.rs` fake the OSC 133 byte stream. This one
//! spawns `/bin/zsh -i` on a PTY with Flux's actual integration script
//! (loaded through the ZDOTDIR bootstrap, exactly as the app does),
//! runs a few commands, and checks that `TerminalState` ends up with
//! the spans, rows and exit codes a user would see. Skips (passes) if
//! there is no `/bin/zsh`.

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::state::TerminalState;
use flux_types::ResolvedTheme;

const ZSH: &str = "/bin/zsh";
const OVERALL_TIMEOUT: Duration = Duration::from_secs(15);

/// A `zsh` running on a PTY, and what it writes.
struct Zsh {
    child: Box<dyn portable_pty::Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    output: mpsc::Receiver<Vec<u8>>,
    /// The PTY's side the terminal holds: resized as a window is.
    master: Box<dyn portable_pty::MasterPty + Send>,
    /// Held so the shell's home is there while it runs.
    _dir: tempfile::TempDir,
}

/// A home of its own for the shell, with Flux's integration loaded
/// through the ZDOTDIR bootstrap (mirroring `App::write_zsh_bootstrap`).
/// Gives the folder that holds it all, the home, and the ZDOTDIR.
pub(crate) fn hermetic_home() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let zdot = dir.path().join("zdot");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&zdot).unwrap();
    let script = dir.path().join("flux-integration.zsh");
    std::fs::write(&script, flux_shell::integration::ZSH_INTEGRATION).unwrap();
    let bootstrap = flux_shell::integration::ZSH_BOOTSTRAP_TEMPLATE
        .replace("__FLUX_INTEGRATION_PATH__", &script.display().to_string());
    std::fs::write(zdot.join(".zshenv"), bootstrap).unwrap();
    // A fixed-width prompt (`%~` would not collapse to `~` here: the
    // temp HOME sits behind macOS's /var → /private/var symlink).
    std::fs::write(home.join(".zshrc"), "PS1='%# '\n").unwrap();
    (dir, home, zdot)
}

/// Start `zsh -i` in a hermetic home on an 80x24 PTY. `None` where
/// no PTY can be had.
fn spawn_zsh() -> Option<Zsh> {
    let (dir, home, zdot) = hermetic_home();
    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows: 24,
        cols: 80,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pair) => pair,
        // Sandboxed runners deny the pty device; that's an environment
        // limit, not a Flux bug.
        Err(e) => {
            eprintln!("openpty unavailable ({e}); skipping");
            return None;
        }
    };
    let mut cmd = CommandBuilder::new(ZSH);
    cmd.arg("-i");
    cmd.env("HOME", &home);
    cmd.env("ZDOTDIR", &zdot);
    cmd.env("TERM", "xterm-256color");
    cmd.env_remove("FLUX_ORIG_ZDOTDIR");
    cmd.cwd(&home);
    let child = pair.slave.spawn_command(cmd).expect("spawn zsh");
    drop(pair.slave);

    let reader = pair.master.try_clone_reader().expect("reader");
    let writer = pair.master.take_writer().expect("writer");
    Some(Zsh {
        child,
        writer,
        output: read_in_background(reader),
        master: pair.master,
        _dir: dir,
    })
}

/// Read `reader` to its end on a thread of its own, sending on what
/// comes.
fn read_in_background(mut reader: Box<dyn Read + Send>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

impl Zsh {
    /// Give the terminal and the PTY `cols` columns, as a window
    /// dragged to that width does.
    fn resize(&self, state: &mut TerminalState, cols: u16) {
        assert!(state.resize(usize::from(cols), 24));
        let size = PtySize {
            rows: 24,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        self.master.resize(size).expect("resize the PTY");
    }

    /// Feed `state` what the shell sends for `wait`.
    fn take_for(&self, state: &mut TerminalState, wait: Duration) {
        let until = Instant::now() + wait;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match self.output.recv_timeout(left) {
                Ok(bytes) => state.process_bytes(&bytes, Instant::now()),
                Err(_) => return,
            }
        }
    }
}

/// Runs `commands` one prompt at a time and returns the terminal state
/// after the shell exits.
fn drive_zsh(commands: &[&str]) -> Option<TerminalState> {
    drive_zsh_resized(commands, &[])
}

/// The same, the window dragged through `widths` at each prompt
/// before its command is sent, and the shell's redraws taken.
fn drive_zsh_resized(commands: &[&str], widths: &[u16]) -> Option<TerminalState> {
    if !std::path::Path::new(ZSH).exists() {
        eprintln!("no {ZSH}; skipping");
        return None;
    }
    let mut zsh = spawn_zsh()?;

    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let mut pending = commands.iter().chain(std::iter::once(&"exit"));
    // One command per prompt: send when a prompt appears, then wait
    // for it to be consumed (live prompt gone) before the next.
    let mut sent_for_this_prompt = false;
    let started = Instant::now();
    loop {
        if started.elapsed() > OVERALL_TIMEOUT {
            drop(zsh.child.kill());
            panic!("zsh e2e timed out; spans so far: {:?}", state.debug_spans());
        }
        match zsh.output.recv_timeout(Duration::from_millis(200)) {
            Ok(bytes) => {
                state.process_bytes(&bytes, Instant::now());
                let at_prompt = state.tracker_live_prompt().is_some();
                if !at_prompt {
                    sent_for_this_prompt = false;
                } else if !sent_for_this_prompt && let Some(cmd) = pending.next() {
                    for &cols in widths {
                        zsh.resize(&mut state, cols);
                    }
                    if !widths.is_empty() {
                        zsh.take_for(&mut state, Duration::from_millis(300));
                    }
                    zsh.writer.write_all(format!("{cmd}\r").as_bytes()).unwrap();
                    zsh.writer.flush().unwrap();
                    sent_for_this_prompt = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if zsh.child.try_wait().ok().flatten().is_some() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(zsh.child.wait());
    Some(state)
}

#[test]
fn real_zsh_session_yields_spans_rows_and_exit_codes() {
    let Some(state) = drive_zsh(&["true", "false", "printf 'x\\ny\\n'"]) else {
        return;
    };
    let spans = state.debug_spans();
    // three closed cycles; `exit` never reaches a new prompt.
    assert!(spans.len() >= 3, "expected ≥3 spans, got {spans:?}");
    let closed: Vec<_> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 3, "three closed spans: {spans:?}");

    let (t, f, p) = (closed[0], closed[1], closed[2]);
    assert_eq!(t.exit_code, Some(0), "true → 0");
    assert_eq!(f.exit_code, Some(1), "false → 1");
    assert_eq!(p.exit_code, Some(0), "printf → 0");

    // Header rows carry the prompt + echo; output rows are exactly the
    // two printf lines.
    let header = state.debug_row_text_abs(t.prompt_start);
    assert!(header.ends_with("true"), "true header row: {header:?}");
    let header = state.debug_row_text_abs(f.prompt_start);
    assert!(header.ends_with("false"), "false header row: {header:?}");
    let out_start = p.output_start.expect("printf has output");
    assert_eq!(
        p.end.unwrap() - out_start,
        2,
        "printf: two output rows: {p:?}"
    );
    assert_eq!(state.debug_row_text_abs(out_start), "x");
    assert_eq!(state.debug_row_text_abs(out_start + 1), "y");
    // The shell draws no prompt, Flux heads the block: the prompt ends
    // where it starts, and the row over it is blank, for the heading.
    assert_eq!(t.prompt_end, Some((t.prompt_start, 0)));
    assert_eq!(state.debug_row_text_abs(t.prompt_start - 1), "");
    // Each header is exactly one row: C fired on the row after the echo.
    assert_eq!(t.output_start, Some(t.prompt_start + 1));
}

/// A real zsh tells Flux what it can run, and tells it again when
/// that changes: an alias and a function made at the prompt are
/// known by the next one; private (`_name`) functions are left out.
#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "`{ : }` is a zsh function body typed at the prompt, not a format string"
)]
fn real_zsh_reports_the_names_it_can_run() {
    let Some(state) = drive_zsh(&[
        "alias fluxalias='echo hi'",
        "fluxfunc() { : }; _fluxprivate() { : }",
        "true",
    ]) else {
        return;
    };
    let names = state.shell_names().expect("zsh said what it can run");
    for known in ["ls", "cd", "if", "fluxalias", "fluxfunc"] {
        assert!(names.contains(known), "{known} is missing");
    }
    assert!(!names.contains("_fluxprivate"));
    assert!(!names.iter().any(|name| name.starts_with("__flux")));
    assert!(names.len() > 100, "only {} names", names.len());
}

/// A program installed after the shell started is known by the next
/// prompt (zsh itself would not see it before `rehash`), and one
/// alias swapped for another — the count unchanged — is too.
#[test]
fn real_zsh_notices_a_new_program_and_a_swapped_alias() {
    let bin = tempfile::tempdir().expect("tempdir");
    let dir = bin.path().display().to_string();
    let Some(state) = drive_zsh(&[
        &format!("path+=({dir}); alias fluxone=ls"),
        // (A folder's change time is kept in whole seconds: the new
        // file must land in a later one than the last look.)
        &format!("sleep 1.1; print '#!/bin/sh' > {dir}/fluxnewtool; chmod +x {dir}/fluxnewtool"),
        "unalias fluxone; alias fluxtwo=ls",
        "true",
    ]) else {
        return;
    };
    let names = state.shell_names().expect("zsh said what it can run");
    assert!(names.contains("fluxnewtool"), "the new program is missing");
    assert!(names.contains("fluxtwo") && !names.contains("fluxone"));
}

/// A window dragged narrow and wide again at each prompt: every block
/// is kept with its output, its header holds its command alone, and
/// the row over it is blank. The shell draws no prompt, so its
/// redraws leave nothing behind.
#[test]
fn real_zsh_resized_at_each_prompt_keeps_every_block_and_its_output() {
    let Some(state) = drive_zsh_resized(
        &["printf 'x\\ny\\n'", "true", "printf 'z\\n'"],
        &[20, 5, 60, 80],
    ) else {
        return;
    };
    let spans = state.debug_spans();
    let closed: Vec<_> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 3, "three blocks kept: {spans:?}");
    for (span, command, output) in [
        (closed[0], "printf 'x\\ny\\n'", &["x", "y"][..]),
        (closed[1], "true", &[][..]),
        (closed[2], "printf 'z\\n'", &["z"][..]),
    ] {
        assert_eq!(state.debug_row_text_abs(span.prompt_start), command);
        assert_eq!(
            state.debug_row_text_abs(span.prompt_start - 1),
            "",
            "{command}: the row over it"
        );
        let first = span.prompt_start + 1;
        let rows: Vec<String> = (first..span.end.unwrap())
            .map(|row| state.debug_row_text_abs(row))
            .collect();
        assert_eq!(rows, output, "{command}: its output");
    }
}
