//! Tests for the PTY: a real shell is started, named, and ended.

use super::*;
use std::time::{Duration, Instant};

/// `/bin/sh` in a PTY of 80 by 24, where one can be had.
fn sh() -> Result<PtyManager> {
    let launch = Launch {
        program: OsStr::new("/bin/sh"),
        args: &[],
        cwd: None,
        env: &[],
        login: false,
    };
    PtyManager::spawn(&launch, 80, 24, Box::new(|| {}))
}

fn gone_within(pid: u32, limit: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if !alive(pid) {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A shell with a HUP trap installed still goes when its pane does.
#[test]
fn a_shell_that_traps_the_hangup_still_ends() {
    let Ok(mut pty) = sh() else {
        eprintln!("SKIPPED: no PTY available here");
        return;
    };
    let pid = pty.child_pid().expect("spawned shell has a pid");
    // Ignore the hangup, and say so once the trap is in place.
    pty.write(b"trap '' HUP; echo TRAP''SET\n").unwrap();
    let start = Instant::now();
    let mut seen = String::new();
    while !seen.contains("TRAPSET") {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "shell never confirmed the trap; saw {seen:?}"
        );
        for event in pty.read_events() {
            if let PtyEvent::Output(bytes) = event {
                seen.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
        thread::sleep(Duration::from_millis(20));
    }

    drop(pty);
    assert!(
        gone_within(pid, Duration::from_secs(5)),
        "shell {pid} ignored the hangup and was not killed"
    );
}

#[test]
fn process_name_finds_this_test_binary_and_rejects_nonsense() {
    let pid = num::i32_from_u32(std::process::id());
    let me = process_name(pid).expect("own name");
    assert!(me.starts_with("flux_terminal"), "{me}");
    // Both routes work for our own process.
    let argv0 = process_argv0(pid).expect("own argv[0]");
    assert!(argv0.contains("flux_terminal"), "{argv0}");
    assert!(kernel_process_name(pid).is_some());
    // pid_t::MAX is not a live process.
    assert_eq!(process_name(libc::pid_t::MAX), None);
}

/// The case that made argv[0] necessary: the executable file is
/// named after a version, the program was started as `claude`.
#[test]
fn argv0_is_read_out_of_a_procargs_block() {
    let mut block = 3i32.to_ne_bytes().to_vec();
    block.extend_from_slice(b"/Users/me/.local/share/claude/versions/2.1.331\0\0\0\0");
    block.extend_from_slice(b"claude\0--resume\0abc\0");
    block.extend_from_slice(b"HOME=/Users/me\0");
    assert_eq!(argv0_from_procargs(&block).as_deref(), Some("claude"));

    // Path-style argv[0], login-shell dash, and junk input.
    assert_eq!(base_name("/opt/homebrew/bin/nvim").as_deref(), Some("nvim"));
    assert_eq!(base_name("vim").as_deref(), Some("vim"));
    assert_eq!(base_name("dir/"), None);
    assert_eq!(argv0_from_procargs(&[]), None);
    assert_eq!(argv0_from_procargs(&[0, 0]), None);
    assert_eq!(argv0_from_procargs(&0i32.to_ne_bytes()), None);
    let mut only_path = 1i32.to_ne_bytes().to_vec();
    only_path.extend_from_slice(b"/bin/sh\0\0");
    assert_eq!(argv0_from_procargs(&only_path), None);
    // argc 0: the string after the path is the environment, not a name.
    let mut no_args = 0i32.to_ne_bytes().to_vec();
    no_args.extend_from_slice(b"/bin/sh\0\0\0HOME=/Users/me\0");
    assert_eq!(argv0_from_procargs(&no_args), None);
}

/// At a prompt nothing is in front of the shell; run a program and
/// its name appears; when it ends, the shell is in front again.
#[test]
fn foreground_process_name_follows_what_is_running() {
    let Ok(mut pty) = sh() else {
        eprintln!("SKIPPED: no PTY available here");
        return;
    };
    let wait_for = |pty: &PtyManager, wanted: Option<&str>| {
        let start = Instant::now();
        loop {
            let name = pty.foreground_process_name();
            if name.as_deref() == wanted {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "foreground stayed {name:?}, wanted {wanted:?}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    };
    wait_for(&pty, None);
    pty.write(b"sleep 30\n").unwrap();
    wait_for(&pty, Some("sleep"));
    pty.write(b"\x03").unwrap();
    wait_for(&pty, None);
}

/// Closing a pane drops its `PtyManager`. The shell must go with
/// it — it used to live on until Flux itself quit, because the
/// reader thread kept the PTY open and nothing signalled the child.
#[test]
fn dropping_the_manager_ends_the_shell() {
    let Ok(pty) = sh() else {
        eprintln!("SKIPPED: no PTY available here");
        return;
    };
    let pid = pty.child_pid().expect("spawned shell has a pid");
    assert!(alive(pid), "shell is running");
    drop(pty);
    assert!(
        gone_within(pid, Duration::from_secs(5)),
        "shell {pid} outlived its pane"
    );
}

/// Bytes without end, and word on a channel when it is dropped.
struct Endless(mpsc::Sender<()>);

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        buf.fill(b'x');
        Ok(buf.len())
    }
}

impl Drop for Endless {
    fn drop(&mut self) {
        // The test may have given up waiting; then no one hears.
        self.0.send(()).ok();
    }
}

/// A pane closed while its shell still writes: the reader has no one
/// to read for, and stops (dropping its end of the PTY) instead of
/// reading on.
#[test]
fn the_reader_stops_when_its_pane_is_gone() {
    let (dropped_tx, dropped) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    drop(rx);
    PtyManager::spawn_reader_thread(Box::new(Endless(dropped_tx)), tx, Box::new(|| {}));
    assert_eq!(
        dropped.recv_timeout(Duration::from_secs(5)),
        Ok(()),
        "the reader was still reading for a pane that is gone"
    );
}

/// While the pane is there, every read reaches it and wakes the
/// event loop, and the end of the shell's output is the last word.
#[test]
fn the_reader_passes_on_output_and_then_the_end() {
    let (tx, rx) = mpsc::channel();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = calls.clone();
    let wake: WakeCallback = Box::new(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    PtyManager::spawn_reader_thread(Box::new(&b"hello"[..]), tx, wake);
    let limit = Duration::from_secs(5);
    assert!(matches!(rx.recv_timeout(limit), Ok(PtyEvent::Output(bytes)) if bytes == b"hello"));
    assert!(matches!(rx.recv_timeout(limit), Ok(PtyEvent::Exited)));
    assert!(rx.recv_timeout(limit).is_err(), "nothing after the end");
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "one wake for each event"
    );
}

/// A program that is not a login shell is run under its own path,
/// with the arguments it was given.
#[test]
fn a_command_is_the_program_and_its_arguments() {
    let args = ["-c".to_string(), "echo hi".to_string()];
    let cmd = command(OsStr::new("/bin/sh"), &args, false).unwrap();
    assert!(!cmd.is_default_prog());
    assert_eq!(cmd.get_argv().as_slice(), ["/bin/sh", "-c", "echo hi"]);
}

/// A login shell is the library's "default program", made to be the
/// program asked for: that is the one it runs under `-name`.
#[test]
fn a_login_shell_is_the_program_asked_for_run_as_the_default_program() {
    let cmd = command(OsStr::new("/bin/sh"), &[], true).unwrap();
    assert!(cmd.is_default_prog());
    assert_eq!(cmd.get_shell(), "/bin/sh");
    assert_eq!(cmd.get_env("SHELL"), Some(OsStr::new("/bin/sh")));
}

/// A login shell cannot be handed arguments, and a program that
/// cannot be run is not swapped for the user's shell of record:
/// each is refused, and the error says which program.
#[test]
fn a_login_shell_with_arguments_or_that_cannot_be_run_is_refused() {
    let args = ["-i".to_string()];
    let e = command(OsStr::new("/bin/sh"), &args, true).unwrap_err();
    assert_eq!(
        format!("{e:#}"),
        "a login shell is started with no arguments, and /bin/sh was given [\"-i\"]"
    );
    let e = command(OsStr::new("/no/such/shell"), &[], true).unwrap_err();
    assert_eq!(
        format!("{e:#}"),
        "cannot start /no/such/shell as a login shell: it is not a program this user can run"
    );
}
