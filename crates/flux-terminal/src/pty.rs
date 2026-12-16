//! PTY management — spawns shells and handles I/O.
//!
//! Wraps portable-pty to provide:
//! - Shell spawning with proper environment setup
//! - Non-blocking reads from PTY output
//! - Writing user input to PTY
//! - Terminal resize handling

#![expect(
    unsafe_code,
    reason = "the terminal device is opened, sized, read and written through libc; every call is in this file and each says why it is sound"
)]

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;

use anyhow::Result;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

// Used where a process is asked for by name (macOS) and in the tests.
#[cfg(any(target_os = "macos", all(test, unix)))]
use flux_types::num;

/// Callback to wake the event loop when PTY output arrives.
pub type WakeCallback = Box<dyn Fn() + Send>;

/// Messages from the PTY read thread to the main thread.
#[derive(Debug)]
pub enum PtyEvent {
    /// New output bytes from the shell.
    Output(Vec<u8>),
    /// The shell process exited.
    Exited,
}

/// Manages a PTY connection to a shell process.
pub struct PtyManager {
    /// The shell. Held so it can be told to quit when the pane closes
    /// — see the `Drop` impl.
    child: Option<Box<dyn Child + Send + Sync>>,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    event_rx: mpsc::Receiver<PtyEvent>,
    cols: u16,
    rows: u16,
}

/// What to call process `pid`: the name it was started under (the
/// basename of its `argv[0]`), else the kernel's short name for it.
///
/// `argv[0]` comes first because the kernel's name is the executable
/// file's, and that can be useless: a natively installed Claude Code
/// runs from a file named after its version, so the kernel calls it
/// `2.1.331` where `ps` and the user say `claude`.
///
/// `None` if the process is gone or not ours to ask — a root-owned
/// program (`sudo vim`) cannot be read by either route.
#[cfg(unix)]
fn process_name(pid: libc::pid_t) -> Option<String> {
    let name = process_argv0(pid)
        .as_deref()
        .and_then(base_name)
        .or_else(|| kernel_process_name(pid))?;
    // Login shells are started as `-zsh`.
    let name = name.trim_start_matches('-').trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The last path component of `argv0`, if any.
#[cfg(unix)]
fn base_name(argv0: &str) -> Option<String> {
    let name = argv0.rsplit('/').next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `argv[0]` out of a `KERN_PROCARGS2` block: a native-endian argc,
/// the executable's path, NUL padding, then the arguments, each
/// NUL-terminated.
#[cfg(any(target_os = "macos", test))]
fn argv0_from_procargs(block: &[u8]) -> Option<String> {
    let header = size_of::<libc::c_int>();
    let argc = libc::c_int::from_ne_bytes(block.get(..header)?.try_into().ok()?);
    if argc < 1 {
        // No arguments: what follows the path is the environment.
        return None;
    }
    let rest = block.get(header..)?;
    let path_end = rest.iter().position(|b| *b == 0)?;
    let rest = rest.get(path_end..)?;
    let arg_start = rest.iter().position(|b| *b != 0)?;
    let arg = rest.get(arg_start..)?.split(|b| *b == 0).next()?;
    Some(String::from_utf8_lossy(arg).into_owned())
}

#[cfg(target_os = "macos")]
fn process_argv0(pid: libc::pid_t) -> Option<String> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    // SAFETY: a null buffer with a size pointer asks only for the size.
    let sized = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            num::u32_from_usize(mib.len()),
            std::ptr::null_mut(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if sized != 0 || size == 0 {
        return None;
    }
    let mut block = vec![0u8; size];
    // SAFETY: `block` is valid for `size` bytes; the kernel writes at
    // most that many and stores the count back in `size`.
    let read = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            num::u32_from_usize(mib.len()),
            block.as_mut_ptr().cast::<libc::c_void>(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if read != 0 {
        return None;
    }
    block.truncate(size);
    argv0_from_procargs(&block)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn process_argv0(pid: libc::pid_t) -> Option<String> {
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let first = cmdline.split(|b| *b == 0).next()?;
    (!first.is_empty()).then(|| String::from_utf8_lossy(first).into_owned())
}

/// The kernel's own short name for `pid` (`comm`).
#[cfg(target_os = "macos")]
fn kernel_process_name(pid: libc::pid_t) -> Option<String> {
    // 2 * MAXCOMLEN + 1, the size libproc documents for names.
    let mut buffer = [0u8; 33];
    // SAFETY: the buffer is valid for `buffer.len()` bytes and
    // proc_name writes at most that many.
    let written = unsafe {
        libc::proc_name(
            pid,
            buffer.as_mut_ptr().cast::<libc::c_void>(),
            num::u32_from_usize(buffer.len()),
        )
    };
    let written = usize::try_from(written).ok().filter(|n| *n > 0)?;
    // `proc_name` writes no more than the buffer holds: all of it,
    // should it ever claim more.
    let name = String::from_utf8_lossy(buffer.get(..written).unwrap_or(&buffer));
    let name = name.trim_end_matches('\0').trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn kernel_process_name(pid: libc::pid_t) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Closing a pane ends its shell, the way closing a terminal window
/// does: hang up, and kill what will not leave.
///
/// Without this the shell outlived its pane until Flux quit — the
/// reader thread holds its own handle on the PTY, so dropping the
/// master never closed it and the kernel never sent the hangup.
impl Drop for PtyManager {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        // Off the UI thread: `kill` sends SIGHUP (the shell passes it
        // on to its jobs), waits about 200ms, then SIGKILLs a shell
        // that ignored it; `wait` reaps so no zombie is left.
        thread::spawn(move || {
            if let Err(e) = child.kill() {
                // Usually: it had already exited on its own.
                log::debug!("PTY child did not take the hangup: {e}");
            }
            if let Err(e) = child.wait() {
                log::warn!("could not reap PTY child: {e}");
            }
        });
    }
}

/// What to run in a PTY, and where.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    /// The program to run.
    pub program: &'a OsStr,
    /// Its arguments.
    pub args: &'a [String],
    /// The folder it starts in. `None` is the user's home folder,
    /// which is the PTY library's rule.
    pub cwd: Option<&'a Path>,
    /// Set in its environment (e.g. the ZDOTDIR bootstrap that loads
    /// shell integration invisibly); a later entry wins.
    pub env: &'a [(String, String)],
}

impl PtyManager {
    /// Run `launch` in a new PTY of `cols` by `rows` cells. `wake` is
    /// called from the reader thread whenever new output arrives, so
    /// the main event loop knows to request a redraw.
    ///
    /// # Errors
    ///
    /// If a folder to start in is given and is not a folder, if the
    /// system will not open a PTY, if the program cannot be started,
    /// or if the PTY will not give up its reader or writer.
    pub fn spawn(launch: &Launch<'_>, cols: u16, rows: u16, wake: WakeCallback) -> Result<Self> {
        let Launch {
            program,
            args,
            cwd,
            env: extra_env,
        } = *launch;
        // portable-pty quietly starts the child in the home folder
        // when the one asked for is missing. Refuse instead.
        if let Some(dir) = cwd
            && !dir.is_dir()
        {
            anyhow::bail!("cannot start in {}: not a folder", dir.display());
        }

        let pty_system = native_pty_system();

        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        // Set up the shell command
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("LANG", "en_US.UTF-8");
        for (key, value) in extra_env {
            cmd.env(key, value);
        }

        // Spawn the shell
        let child = pair.slave.spawn_command(cmd)?;
        // Drop the slave — the child owns it now
        drop(pair.slave);

        // Get handles for reading and writing
        let reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        // Spawn reader thread — sends output to main thread via channel
        let (event_tx, event_rx) = mpsc::channel();
        Self::spawn_reader_thread(reader, event_tx, wake);

        log::info!(
            "PTY spawned: {} ({}x{})",
            program.to_string_lossy(),
            cols,
            rows
        );

        Ok(Self {
            child: Some(child),
            master: pair.master,
            writer,
            event_rx,
            cols,
            rows,
        })
    }

    /// Name of the program in the terminal's foreground, when it is
    /// something other than the shell itself: `vim`, `cargo`,
    /// `claude`. `None` at a shell prompt, or when it cannot be found
    /// out. This is the process group the terminal delivers Ctrl+C to.
    ///
    /// Known gaps, all of which read as "no name": a root-owned
    /// program (`sudo vim`); a pipeline whose first command has exited
    /// (`git log | less` once git is done — the group's leader is
    /// gone); a shell that `exec`ed another program (same pid).
    #[cfg(unix)]
    #[must_use]
    pub fn foreground_process_name(&self) -> Option<String> {
        let foreground = self.master.process_group_leader()?;
        if u32::try_from(foreground).ok() == self.child_pid() {
            return None;
        }
        process_name(foreground)
    }

    #[cfg(not(unix))]
    pub fn foreground_process_name(&self) -> Option<String> {
        None
    }

    /// Process id of the shell, while it is ours.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(|child| child.process_id())
    }

    /// Read any pending PTY output. Non-blocking — returns empty vec if nothing new.
    #[must_use]
    pub fn read_events(&self) -> Vec<PtyEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event);
        }
        events
    }

    /// Write bytes to the PTY (user input).
    ///
    /// # Errors
    ///
    /// If the write or the flush fails, as it does once the child has
    /// gone.
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.writer.write_all(data)?;
        self.writer.flush()?;
        Ok(())
    }

    /// Resize the PTY (called when window size changes).
    ///
    /// # Errors
    ///
    /// If the system refuses the new size. `cols()` and `rows()`
    /// report the size asked for even then.
    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.cols = cols;
        self.rows = rows;
        self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        Ok(())
    }

    /// Width of the PTY in cells, as last set.
    #[must_use]
    pub const fn cols(&self) -> u16 {
        self.cols
    }

    /// Height of the PTY in cells, as last set.
    #[must_use]
    pub const fn rows(&self) -> u16 {
        self.rows
    }

    /// True when the child process has put the PTY into raw-ish mode —
    /// either `ICANON` (canonical/cooked mode) or `ECHO` is off. Programs
    /// like fzf, ssh password prompts, and readline-driven tools flip these
    /// bits when they want unbuffered keystrokes.
    ///
    /// Alt-screen programs (vim, less, man, htop) don't always change
    /// termios, so the caller should OR this with a check on
    /// `TerminalState::is_alt_screen`.
    #[cfg(unix)]
    #[must_use]
    pub fn is_raw_mode(&self) -> bool {
        use std::os::unix::io::RawFd;
        let Some(fd): Option<RawFd> = self.master.as_raw_fd() else {
            return false;
        };
        let mut termios: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &raw mut termios) } != 0 {
            return false;
        }
        let canonical = (termios.c_lflag & libc::ICANON) != 0;
        let echo = (termios.c_lflag & libc::ECHO) != 0;
        !canonical || !echo
    }

    #[cfg(not(unix))]
    pub fn is_raw_mode(&self) -> bool {
        false
    }

    /// Spawn the background reader thread.
    fn spawn_reader_thread(
        mut reader: Box<dyn Read + Send>,
        tx: mpsc::Sender<PtyEvent>,
        wake: WakeCallback,
    ) {
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => {
                        drop(tx.send(PtyEvent::Exited));
                        wake();
                        break;
                    }
                    Ok(n) => {
                        // A reader that claims more bytes than the
                        // buffer holds cannot be believed again.
                        let Some(read) = buf.get(..n) else {
                            log::error!(
                                "the PTY reader says it read {n} bytes into a buffer of {}; reading stops",
                                buf.len()
                            );
                            drop(tx.send(PtyEvent::Exited));
                            wake();
                            break;
                        };
                        drop(tx.send(PtyEvent::Output(read.to_vec())));
                        wake(); // Tell the event loop to redraw
                    }
                    Err(e) => {
                        log::error!("PTY read error: {e}");
                        drop(tx.send(PtyEvent::Exited));
                        wake();
                        break;
                    }
                }
            }
        });
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// `/bin/sh` in a PTY of 80 by 24, where one can be had.
    fn sh() -> Result<PtyManager> {
        let launch = Launch {
            program: OsStr::new("/bin/sh"),
            args: &[],
            cwd: None,
            env: &[],
        };
        PtyManager::spawn(&launch, 80, 24, Box::new(|| {}))
    }

    /// True while `pid` exists (a zombie still counts).
    fn alive(pid: u32) -> bool {
        // SAFETY: signal 0 sends nothing; it only checks the pid.
        unsafe { libc::kill(num::i32_from_u32(pid), 0) == 0 }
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
}

impl std::fmt::Debug for PtyManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtyManager").finish_non_exhaustive()
    }
}
