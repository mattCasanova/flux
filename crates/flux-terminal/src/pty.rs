//! PTY management — spawns shells and handles I/O.
//!
//! Wraps portable-pty to provide:
//! - Shell spawning with proper environment setup
//! - Non-blocking reads from PTY output
//! - Writing user input to PTY
//! - Terminal resize handling

use std::io::{Read, Write};
use std::sync::mpsc;
use std::thread;

use anyhow::Result;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

/// Callback to wake the event loop when PTY output arrives.
pub type WakeCallback = Box<dyn Fn() + Send>;

/// Messages from the PTY read thread to the main thread.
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

impl PtyManager {
    /// Spawn a shell in a new PTY.
    /// `wake` is called from the reader thread whenever new output arrives,
    /// so the main event loop knows to request a redraw. `extra_env`
    /// entries are set on the child (e.g. the ZDOTDIR bootstrap that
    /// loads shell integration invisibly).
    pub fn spawn(
        shell_path: &str,
        cols: u16,
        rows: u16,
        wake: WakeCallback,
        extra_env: &[(String, String)],
    ) -> Result<Self> {
        let pty_system = native_pty_system();

        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        // Set up the shell command
        let mut cmd = CommandBuilder::new(shell_path);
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

        log::info!("PTY spawned: {} ({}x{})", shell_path, cols, rows);

        Ok(Self {
            child: Some(child),
            master: pair.master,
            writer,
            event_rx,
            cols,
            rows,
        })
    }

    /// Process id of the shell, while it is ours.
    pub fn child_pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(|child| child.process_id())
    }

    /// Read any pending PTY output. Non-blocking — returns empty vec if nothing new.
    pub fn read_events(&self) -> Vec<PtyEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event);
        }
        events
    }

    /// Write bytes to the PTY (user input).
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.writer.write_all(data)?;
        self.writer.flush()?;
        Ok(())
    }

    /// Resize the PTY (called when window size changes).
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

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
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
    pub fn is_raw_mode(&self) -> bool {
        use std::os::unix::io::RawFd;
        let Some(fd): Option<RawFd> = self.master.as_raw_fd() else {
            return false;
        };
        let mut termios: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut termios) } != 0 {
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
                        let _ = tx.send(PtyEvent::Exited);
                        wake();
                        break;
                    }
                    Ok(n) => {
                        let _ = tx.send(PtyEvent::Output(buf[..n].to_vec()));
                        wake(); // Tell the event loop to redraw
                    }
                    Err(e) => {
                        log::error!("PTY read error: {}", e);
                        let _ = tx.send(PtyEvent::Exited);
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

    /// True while `pid` exists (a zombie still counts).
    fn alive(pid: u32) -> bool {
        // SAFETY: signal 0 sends nothing; it only checks the pid.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }

    fn gone_within(pid: u32, limit: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if !alive(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// A shell with a HUP trap installed still goes when its pane does.
    #[test]
    fn a_shell_that_traps_the_hangup_still_ends() {
        let Ok(mut pty) = PtyManager::spawn("/bin/sh", 80, 24, Box::new(|| {}), &[]) else {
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
            std::thread::sleep(Duration::from_millis(20));
        }

        drop(pty);
        assert!(
            gone_within(pid, Duration::from_secs(5)),
            "shell {pid} ignored the hangup and was not killed"
        );
    }

    /// Closing a pane drops its `PtyManager`. The shell must go with
    /// it — it used to live on until Flux itself quit, because the
    /// reader thread kept the PTY open and nothing signalled the child.
    #[test]
    fn dropping_the_manager_ends_the_shell() {
        let Ok(pty) = PtyManager::spawn("/bin/sh", 80, 24, Box::new(|| {}), &[]) else {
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
