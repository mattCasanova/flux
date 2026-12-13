//! The last session: the layout of tabs and splits is saved as it
//! changes and read back at the next launch (`[session] restore`).
//! Shells start fresh in the folders the old ones were in; what they
//! were running, and their scrollback, are not kept.
//!
//! Rules, each there because its absence lost someone's session:
//!
//! - **Saved as you go**, not only on a clean quit: after every change
//!   to the tabs. A crash, a killed process or a logout that sends no
//!   goodbye still leaves the latest picture on disk.
//! - **One owner.** The first running Flux claims the session with a
//!   lock file; a second one started beside it neither restores nor
//!   saves, so it cannot open a copy of the first one's tabs or wipe
//!   them when it closes.
//! - **Closing the last tab ends the session**: the file is removed
//!   and the next launch opens one new tab.
//! - **A file that cannot be used is set aside**, as `last.toml.bad`,
//!   and said on screen. So is one that was being loaded when Flux
//!   died, so that a layout Flux cannot survive is met only once.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use flux_renderer::NoticeTone;
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::Layout;

/// The claim on the saved session, held while this Flux runs.
pub(crate) struct Session {
    /// The saved layout.
    file: PathBuf,
    /// Holds this process's id while the claim stands.
    lock: PathBuf,
}

impl Session {
    /// Claim the session kept in `dir`. `None` when another running
    /// Flux holds it, or when the claim cannot be made; this Flux then
    /// runs with no saved session at all.
    pub(crate) fn claim(dir: &Path) -> Option<Self> {
        let lock = dir.join("owner.pid");
        // Twice: once more after clearing a claim left by a process
        // that is gone.
        for _ in 0..2 {
            match write_new(&lock, std::process::id().to_string().as_bytes()) {
                Ok(()) => {
                    return Some(Self {
                        file: dir.join("last.toml"),
                        lock,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let owner = std::fs::read_to_string(&lock)
                        .ok()
                        .and_then(|text| text.trim().parse::<u32>().ok());
                    if owner.is_some_and(process_is_running) {
                        log::info!("another Flux owns the saved session; this one keeps none");
                        return None;
                    }
                    // Left by a Flux that died, or not a pid at all.
                    remove(&lock);
                }
                Err(e) => {
                    log::error!("could not claim the session in {}: {e}", dir.display());
                    return None;
                }
            }
        }
        log::error!("could not claim the session in {}", dir.display());
        None
    }

    /// Where a layout sits while it is being loaded.
    fn loading(&self) -> PathBuf {
        self.file.with_extension("toml.loading")
    }

    /// Where a layout that could not be used is kept for a look.
    fn bad(&self) -> PathBuf {
        self.file.with_extension("toml.bad")
    }

    /// The saved layout, if there is one, moved aside while it loads.
    /// A layout still marked as loading from the last run is one Flux
    /// did not survive: it is set aside and reported, not tried again.
    fn take_layout(&self) -> Result<Option<Layout>> {
        let loading = self.loading();
        if loading.exists() {
            self.set_aside(&loading);
            anyhow::bail!("Flux stopped while loading it last time");
        }
        match std::fs::rename(&self.file, &loading) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("moving {}", self.file.display())),
        }
        let read = read_layout(&loading);
        if read.is_err() {
            self.set_aside(&loading);
        }
        read.map(Some)
    }

    /// Keep an unusable layout as `last.toml.bad`, replacing any
    /// older one.
    fn set_aside(&self, file: &Path) {
        if let Err(e) = std::fs::rename(file, self.bad()) {
            log::error!("could not set {} aside: {e}", file.display());
            remove(file);
        }
    }

    /// Write `layout` over the saved one. Written beside it and moved
    /// into place, so a crash part-way cannot leave half a layout.
    fn write(&self, layout: &Layout) -> Result<()> {
        let text = layout.to_toml()?;
        let partial = self.file.with_extension("toml.partial");
        let moved = write_private(&partial, text.as_bytes())
            .and_then(|()| std::fs::rename(&partial, &self.file))
            .with_context(|| format!("writing {}", self.file.display()));
        if moved.is_err() {
            remove(&partial);
        }
        moved
    }
}

impl Drop for Session {
    /// Give up the claim, so the next Flux to start can take it.
    fn drop(&mut self) {
        remove(&self.lock);
    }
}

impl App {
    /// Open the first tabs. With a claimed `session` and restoring
    /// on, the saved ones; otherwise, or when they cannot be opened,
    /// one new tab. `size` is the grid a pane filling the window gets.
    ///
    /// Call once the renderer exists: this lays the tabs out and
    /// draws the chrome.
    pub(crate) fn open_session(
        &mut self,
        session: Option<Session>,
        size: (usize, usize),
    ) -> Result<()> {
        self.session = session;
        if !self.restore_session(size) {
            let new = self.pane_maker(size)(SpawnSpec::default());
            self.mux.create_tab(new)?;
        }
        // Panes have no size until now: lay the tab out, tell each
        // shell its size, draw the sidebar and title. Saves, too.
        self.after_tab_switch();
        // Restoring may have left a message.
        self.refresh_notice();
        Ok(())
    }

    /// Open the saved tabs, if this Flux owns a session, restoring is
    /// on and there is a saved layout. True when tabs were opened. A
    /// layout that cannot be used is said on screen and logged.
    fn restore_session(&mut self, size: (usize, usize)) -> bool {
        if !self.config.session.restore {
            return false;
        }
        let Some(session) = &self.session else {
            return false;
        };
        let loading = session.loading();
        let layout = match session.take_layout() {
            Ok(Some(layout)) => layout,
            Ok(None) => return false,
            Err(e) => {
                self.report_failed_restore(&e);
                return false;
            }
        };
        let mut make = self.pane_maker(size);
        let restored = self.mux.restore(&layout, |folder| {
            make(SpawnSpec {
                cwd: folder.map(Path::to_path_buf),
                ..SpawnSpec::default()
            })
        });
        match restored {
            Ok(moved) => {
                // Loaded and standing: the copy is no longer needed.
                // (The caller's layout pass saves the new picture.)
                remove(&loading);
                if moved > 0 {
                    let (folders, panes) = if moved == 1 {
                        ("folder", "that pane")
                    } else {
                        ("folders", "those panes")
                    };
                    self.flash_notice(
                        format!(
                            "session restored — {moved} {folders} could not be used; \
                             {panes} opened in the default folder"
                        ),
                        NoticeTone::Info,
                    );
                }
                true
            }
            Err(e) => {
                if let Some(session) = &self.session {
                    session.set_aside(&loading);
                }
                self.report_failed_restore(&e);
                false
            }
        }
    }

    fn report_failed_restore(&mut self, error: &anyhow::Error) {
        // Debug form: the text can quote folder names that came from
        // terminal output.
        log::error!(
            "could not restore the last session: {:?}",
            format!("{error:#}")
        );
        // One line on screen: the cause, not the trail that led to it.
        let why: String = error
            .root_cause()
            .to_string()
            .chars()
            .filter(|c| !c.is_control())
            .take(70)
            .collect();
        self.flash_notice(
            format!("could not restore the last session: {why}"),
            NoticeTone::Warning,
        );
    }

    /// Bring the saved layout in line with the tabs as they stand.
    /// Called after every change to them, and on the way out.
    ///
    /// With no tabs left (the last one was closed), or with restoring
    /// switched off, there is nothing to come back to and the file is
    /// removed. So is a file that could not be replaced: an old layout
    /// must never pass for the latest.
    pub(crate) fn save_session(&self) {
        let Some(session) = &self.session else {
            return;
        };
        let layout = self
            .config
            .session
            .restore
            .then(|| self.mux.layout())
            .flatten();
        let Some(layout) = layout else {
            remove(&session.file);
            return;
        };
        if let Err(e) = session.write(&layout) {
            log::error!("could not save the session: {:?}", format!("{e:#}"));
            remove(&session.file);
        }
    }

    /// The loop is ending: save, and give up the claim.
    pub(crate) fn close_session(&mut self) {
        self.save_session();
        self.session = None;
    }
}

/// Read and check the layout in `file`, which must not be huge.
fn read_layout(file: &Path) -> Result<Layout> {
    let size = std::fs::metadata(file)
        .with_context(|| format!("reading {}", file.display()))?
        .len();
    anyhow::ensure!(
        size <= crate::mux::layout::MAX_FILE_BYTES as u64,
        "the saved layout is {size} bytes, far more than any real one"
    );
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    Layout::from_toml(&text)
}

/// Create `file`, which must not exist yet, holding `bytes`.
fn write_new(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    private(&mut options);
    options.open(file)?.write_all(bytes)
}

/// Write `bytes` to `file`, replacing it, readable by this user only:
/// a layout lists the folders the user works in.
fn write_private(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    private(&mut options);
    options.open(file)?.write_all(bytes)
}

#[cfg(unix)]
fn private(options: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

#[cfg(not(unix))]
fn private(_options: &mut std::fs::OpenOptions) {}

/// True while a process with this id exists.
#[cfg(unix)]
fn process_is_running(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 sends nothing; it only asks about the pid.
    // "No permission" (EPERM) still means the process is there.
    let answer = unsafe { libc::kill(pid, 0) };
    answer == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Not known how to ask here: treat the claim as stale, which is the
/// single-instance behavior.
#[cfg(not(unix))]
fn process_is_running(_pid: u32) -> bool {
    false
}

/// Remove `file`; its absence is fine, any other failure is logged.
fn remove(file: &Path) {
    match std::fs::remove_file(file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::error!("could not remove {}: {e}", file.display()),
    }
}
