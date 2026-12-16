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

mod argv0;
#[cfg(any(target_os = "macos", test))]
use argv0::argv0_from_procargs;
#[cfg(unix)]
use argv0::base_name;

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
    /// Run it as a login shell: started under its own name with `-`
    /// before it (`-zsh`), which is how every shell is told. It then
    /// reads its login files (`.zprofile`, `.bash_profile`,
    /// `.profile`). It takes no arguments.
    pub login: bool,
}

/// The command for `program` with `args`; as a login shell if
/// `login`.
///
/// The PTY library gives a program a first argument of its own
/// choosing only for its "default program": the shell `SHELL` names
/// in the command's own environment, run under its name with `-`
/// before it and with no arguments. So a login shell is asked for
/// that way. For a `SHELL` it cannot run, the library would go on,
/// with a warning, to the shell in the password database: that is
/// refused here.
fn command(program: &OsStr, args: &[String], login: bool) -> Result<CommandBuilder> {
    if !login {
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        return Ok(cmd);
    }
    anyhow::ensure!(
        args.is_empty(),
        "a login shell is started with no arguments, and {} was given {args:?}",
        program.display()
    );
    let mut cmd = CommandBuilder::new_default_prog();
    cmd.env("SHELL", program);
    anyhow::ensure!(
        OsStr::new(&cmd.get_shell()) == program,
        "cannot start {} as a login shell: it is not a program this user can run",
        program.display()
    );
    Ok(cmd)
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
            login,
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

        let mut cmd = command(program, args, login)?;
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
            "PTY spawned: {}{} ({cols}x{rows})",
            program.to_string_lossy(),
            if login { ", a login shell" } else { "" },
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
        // SAFETY: `termios` is a C struct of integers and integer
        // arrays, for which all zeros is a value.
        let mut termios: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: `fd` is the PTY master, open for as long as `self`
        // is; `termios` is a whole struct the call may write to.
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

    /// Spawn the background reader thread. It ends when the shell's
    /// side closes, or when the pane does: a `PtyManager` dropped
    /// takes the events' receiver with it, and there is then no one
    /// to read for.
    fn spawn_reader_thread(
        mut reader: Box<dyn Read + Send>,
        tx: mpsc::Sender<PtyEvent>,
        wake: WakeCallback,
    ) {
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                let event = match reader.read(&mut buf) {
                    Ok(0) => PtyEvent::Exited,
                    Ok(n) => {
                        if let Some(read) = buf.get(..n) {
                            PtyEvent::Output(read.to_vec())
                        } else {
                            // A reader that claims more bytes than
                            // the buffer holds cannot be believed
                            // again.
                            log::error!(
                                "the PTY reader says it read {n} bytes into a buffer of {}; reading stops",
                                buf.len()
                            );
                            PtyEvent::Exited
                        }
                    }
                    Err(e) => {
                        log::error!("PTY read error: {e}");
                        PtyEvent::Exited
                    }
                };
                let last = matches!(event, PtyEvent::Exited);
                if tx.send(event).is_err() {
                    // Not an error: the pane was closed while its
                    // shell still had something to say. This is
                    // found at the first read after the pane went. A
                    // shell that writes nothing leaves the reader
                    // waiting in `read` until the shell ends, which
                    // it does when the pane is dropped (the child is
                    // killed), and that ends the read.
                    log::debug!("the PTY's pane is gone; its reader stops");
                    break;
                }
                wake(); // Tell the event loop to redraw
                if last {
                    break;
                }
            }
        });
    }
}

impl std::fmt::Debug for PtyManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtyManager").finish_non_exhaustive()
    }
}

/// True while `pid` exists (a zombie still counts). For the tests;
/// it is here because this file holds every unsafe call.
#[cfg(all(test, unix))]
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 sends nothing; it only checks the pid.
    unsafe { libc::kill(num::i32_from_u32(pid), 0) == 0 }
}

#[cfg(all(test, unix))]
mod tests;
