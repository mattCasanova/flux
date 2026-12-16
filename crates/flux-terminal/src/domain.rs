//! The Domain abstraction — "how to spawn a PTY in this context".
//!
//! v0.4's single most important decision (see plans/milestones/
//! v0.4-multipane.md): only [`LocalDomain`](crate::LocalDomain)
//! exists today, but the mux daemon (`UnixDomain`), spawned
//! ssh (`SshDomainSimple`), auto-tmux (`SshDomainTmux`) and native russh
//! (`SshDomainNative`) each become a drop-in trait impl instead of a
//! refactor through the event loop.

use std::path::PathBuf;

use anyhow::Result;

use crate::pty::{PtyEvent, PtyManager, WakeCallback};

/// Unique identifier for a domain within a session.
pub type DomainId = u64;
/// Unique identifier for a pane within a session.
pub type PaneId = u64;

/// What to run in a new pane, and where. The default is the domain's
/// own shell in the folder the domain starts shells in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpawnSpec {
    /// Program and arguments to run in place of the shell. The pane
    /// ends when it exits. `None` runs the domain's shell. Must not be
    /// `Some` of an empty list.
    pub command: Option<Vec<String>>,
    /// Folder to start in. `None` leaves it to the domain (the local
    /// one starts in the home folder). A folder that does not exist
    /// is an error, not a quiet fallback: the caller knows what the
    /// user asked for and what to tell them. A caller that would
    /// rather fall back checks the folder itself before asking.
    pub cwd: Option<PathBuf>,
    /// Environment for this pane, set after the domain's own.
    pub env: Vec<(String, String)>,
}

/// One end of a spawned shell — everything the app needs from a PTY,
/// abstracted so remote panes can satisfy it too.
pub trait Pty: Send {
    /// Write bytes to the shell (user input).
    ///
    /// # Errors
    ///
    /// When the shell cannot take the bytes; for a local PTY, when
    /// the write or the flush fails, as it does once the child has
    /// gone.
    fn write(&mut self, data: &[u8]) -> Result<()>;
    /// Drain pending output events. Non-blocking.
    fn read_events(&self) -> Vec<PtyEvent>;
    /// Resize the shell's view.
    ///
    /// # Errors
    ///
    /// When the new size cannot be set; for a local PTY, when the
    /// system refuses the resize.
    fn resize(&mut self, cols: u16, rows: u16) -> Result<()>;
    /// True when the child has the PTY in termios-raw mode. Remote
    /// domains that can't know report `false`.
    fn is_raw_mode(&self) -> bool {
        false
    }
    /// Name of the foreground program when it is not the shell
    /// (`vim`, `claude`). Domains that cannot know report `None`.
    fn foreground_process_name(&self) -> Option<String> {
        None
    }
}

impl Pty for PtyManager {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        Self::write(self, data)
    }

    fn read_events(&self) -> Vec<PtyEvent> {
        Self::read_events(self)
    }

    fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        Self::resize(self, cols, rows)
    }

    fn is_raw_mode(&self) -> bool {
        Self::is_raw_mode(self)
    }

    fn foreground_process_name(&self) -> Option<String> {
        Self::foreground_process_name(self)
    }
}

/// A place panes can be spawned — the local machine today; a mux
/// daemon or an SSH host later.
pub trait Domain: Send {
    /// Start what `spec` asks for in this domain. `wake` is invoked
    /// from the reader side whenever output arrives so the event loop
    /// can schedule a redraw.
    ///
    /// # Errors
    ///
    /// When the domain cannot start it. The local domain fails if
    /// `spec.cwd` is not a folder, if no PTY can be opened, or if the
    /// program will not start.
    fn spawn_pane(
        &self,
        spec: &SpawnSpec,
        cols: u16,
        rows: u16,
        wake: WakeCallback,
    ) -> Result<Box<dyn Pty + Send>>;

    /// Unique identifier for this domain.
    fn id(&self) -> DomainId;

    /// Human-readable name ("local", "ssh:devbox", …).
    fn name(&self) -> &str;

    /// Whether the shell this domain runs marks its prompts and
    /// commands (OSC 133), as a shell with Flux's integration does.
    /// One that does not is a plain terminal: nothing tells Flux
    /// when it is at a prompt, so every key goes to it.
    fn shell_marks_prompts(&self) -> bool {
        true
    }
}
