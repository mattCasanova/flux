//! The last session: the layout of tabs and splits is saved as it
//! changes and read back at the next launch (`[session] restore`).
//! Shells start fresh in the folders the old ones were in; what they
//! were running, and their scrollback, are not kept.
//!
//! Rules, each there because its absence lost someone's session:
//!
//! - **Saved as you go**, not only on a clean quit: within a second
//!   of any change to the tabs, or of a shell changing folder. A
//!   crash, a killed process or a logout that sends no goodbye still
//!   leaves a picture at most that old on disk. (Not at once: each
//!   save flushes to disk, and a program that reports a new folder in
//!   a loop must not be able to make Flux do that without pause.)
//! - **One owner.** The running Flux that holds the lock on
//!   `owner.lock` owns the session. The kernel drops the lock when
//!   that process ends, however it ends, so a claim can never outlive
//!   its owner. A second Flux started beside the first says so, and
//!   neither restores nor saves, for as long as it runs: taking the
//!   session over later would let a scratch window overwrite, or on
//!   closing delete, the tabs the user means to come back to.
//! - **Closing the last tab ends the session**: the file is removed
//!   and the next launch opens one new tab.
//! - **A layout that cannot be used is set aside** as `last.toml.bad`
//!   and said on screen. So is one Flux died loading: the mark
//!   `last.toml.loading` stays until the first frame has been drawn,
//!   so a layout Flux cannot survive is met only once.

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
    /// Open, and locked, for as long as the claim stands.
    _lock: std::fs::File,
    /// The text last written, to skip a write that would change
    /// nothing.
    written: Option<String>,
    /// True while saving is failing, so it is reported once, not at
    /// every change.
    failing: bool,
}

impl Session {
    /// Claim the session kept in `dir`. `Ok(None)` when another
    /// running Flux holds it.
    pub(crate) fn claim(dir: &Path) -> Result<Option<Self>> {
        let path = dir.join("owner.lock");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(false);
        private(&mut options);
        let lock = options
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        if !lock_now(&lock).with_context(|| format!("locking {}", path.display()))? {
            return Ok(None);
        }
        Ok(Some(Self {
            file: dir.join("last.toml"),
            _lock: lock,
            written: None,
            failing: false,
        }))
    }

    /// The mark that a layout is being loaded: the layout itself,
    /// moved here until Flux has drawn a frame with it.
    fn loading(&self) -> PathBuf {
        self.file.with_extension("toml.loading")
    }

    /// Where a layout that could not be used is kept for a look.
    fn bad(&self) -> PathBuf {
        self.file.with_extension("toml.bad")
    }

    /// The saved layout, if there is one, moved aside while it loads.
    /// A layout still marked as loading from the last run is one Flux
    /// did not survive: it is set aside and reported, not tried again
    /// (and neither is the copy of it that run may have saved).
    fn take_layout(&self) -> Result<Option<Layout>> {
        let loading = self.loading();
        if loading.exists() {
            self.set_aside(&loading);
            remove(&self.file);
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

    /// Write `layout` over the saved one, unless it is what is there
    /// already. Written beside it, flushed to disk and moved into
    /// place, so a crash or a power cut part-way cannot leave half a
    /// layout.
    fn write(&mut self, layout: &Layout) -> Result<()> {
        let text = layout.to_toml()?;
        if self.written.as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        let partial = self.file.with_extension("toml.partial");
        let moved = write_private(&partial, text.as_bytes())
            .and_then(|()| std::fs::rename(&partial, &self.file))
            .with_context(|| format!("writing {}", self.file.display()));
        match moved {
            Ok(()) => {
                self.written = Some(text);
                Ok(())
            }
            Err(e) => {
                remove(&partial);
                Err(e)
            }
        }
    }

    /// Remove the saved layout: there is nothing to come back to.
    fn forget(&mut self) {
        remove(&self.file);
        self.written = None;
    }
}

impl super::Terminals {
    /// A frame has been drawn. If the tabs on screen were restored,
    /// Flux has now survived them: drop the "loading" mark.
    pub(crate) fn confirm_restore(&mut self) {
        if !std::mem::take(&mut self.restore_unconfirmed) {
            return;
        }
        if let Some(session) = &self.session {
            remove(&session.loading());
        }
    }

    /// The tabs changed, or a shell changed folder, at `now`: the
    /// saved layout is out of date. It is written within
    /// [`SAVE_DELAY`], by [`super::App::run_timers`]; changes until
    /// then ride on that write.
    pub(crate) fn session_changed(&mut self, now: std::time::Instant) {
        if self.session.is_some() && self.session_save_due.is_none() {
            self.session_save_due = Some(now + SAVE_DELAY);
        }
    }
}

impl App {
    /// Claim the session kept in `dir` and open the first tabs: the
    /// saved ones, or one new tab. `size` is the grid a pane filling
    /// the window gets.
    ///
    /// Call once the window and renderer stand. A launch that fails
    /// before then never gets here, and so never touches the session.
    pub(crate) fn open_session(&mut self, dir: &Path, size: (usize, usize)) -> Result<()> {
        match Session::claim(dir) {
            Ok(Some(session)) => self.term.session = Some(session),
            Ok(None) => {
                log::info!("another Flux owns the saved session; this one keeps none");
                self.flash_notice(
                    "another Flux is running — this window's tabs will not be kept".into(),
                    NoticeTone::Info,
                );
            }
            Err(e) => {
                log::error!("could not claim the session: {e:#}");
                self.flash_notice(
                    "tabs will not be kept: the session folder cannot be used".into(),
                    NoticeTone::Warning,
                );
            }
        }
        if !self.restore_session(size) {
            let new = self.pane_maker(size)(SpawnSpec::default());
            self.term.mux.create_tab(new)?;
        }
        // Panes have no size until now: lay the tab out, tell each
        // shell its size, draw the sidebar and title.
        self.after_tab_switch();
        // The first save is not put off: the layout was moved aside
        // to load it, and must be back under its name at once.
        self.save_session();
        // Claiming or restoring may have left a message.
        self.refresh_notice();
        Ok(())
    }

    /// Open the saved tabs, if this Flux owns the session, restoring
    /// is on and there is a saved layout. True when tabs were opened.
    /// A layout that cannot be used is said on screen and logged.
    fn restore_session(&mut self, size: (usize, usize)) -> bool {
        let Some(session) = &self.term.session else {
            return false;
        };
        if !self.prefs.config.session.restore {
            // Off: keep nothing on disk that lists the user's folders.
            remove(&session.loading());
            remove(&session.bad());
            return false;
        }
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
        let restored = self.term.mux.restore(&layout, |folder| {
            make(SpawnSpec {
                cwd: folder.map(Path::to_path_buf),
                ..SpawnSpec::default()
            })
        });
        match restored {
            Ok(moved) => {
                // The mark stays until a frame has been drawn.
                self.term.restore_unconfirmed = true;
                if moved > 0 {
                    log::warn!("session restored; {moved} folder(s) could not be used");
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
                if let Some(session) = &self.term.session {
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
        // One line on screen: the cause, not the trail that led to it,
        // and the tab or group it is in, counted from 1 as a person
        // counts them (a bad name, say: which one).
        let cause = error.root_cause().to_string();
        let why: String = match error.downcast_ref() {
            Some(flux_mux::Within::Tab(index)) => format!("tab {}: {cause}", index + 1),
            Some(flux_mux::Within::Group(number)) => format!("group {}: {cause}", number + 1),
            None => cause,
        }
        .chars()
        .filter(|c| !c.is_control())
        .take(70)
        .collect();
        self.flash_notice(
            format!("last session not restored (kept as last.toml.bad): {why}"),
            NoticeTone::Warning,
        );
    }

    /// Bring the saved layout in line with the tabs as they stand,
    /// now.
    ///
    /// With no tabs left (the last one was closed), or with restoring
    /// switched off, there is nothing to come back to and the file is
    /// removed. A save that fails leaves the last good layout in
    /// place and says so on screen, once: a slightly old layout is
    /// better than none, as long as the user knows.
    pub(crate) fn save_session(&mut self) {
        self.term.session_save_due = None;
        let layout = self
            .prefs
            .config
            .session
            .restore
            .then(|| self.term.mux.layout())
            .flatten();
        let Some(session) = &mut self.term.session else {
            return;
        };
        let Some(layout) = layout else {
            session.forget();
            return;
        };
        match session.write(&layout) {
            Ok(()) => session.failing = false,
            Err(e) => {
                log::error!("could not save the session: {:?}", format!("{e:#}"));
                if !std::mem::replace(&mut session.failing, true) {
                    self.flash_notice(
                        "could not save the session — see the log".into(),
                        NoticeTone::Warning,
                    );
                }
            }
        }
    }

    /// The loop is ending: save, and give up the claim. Getting this
    /// far with restored tabs means Flux survived them, whether or
    /// not a frame was ever drawn.
    pub(crate) fn close_session(&mut self) {
        self.term.confirm_restore();
        self.save_session();
        self.term.session = None;
    }
}

/// The longest a change to the tabs waits before it is on disk.
pub(super) const SAVE_DELAY: std::time::Duration = std::time::Duration::from_secs(1);

/// Read and check the layout in `file`, which must not be huge.
fn read_layout(file: &Path) -> Result<Layout> {
    let size = std::fs::metadata(file)
        .with_context(|| format!("reading {}", file.display()))?
        .len();
    anyhow::ensure!(
        // A size too large for a `usize` is larger than the limit.
        usize::try_from(size).is_ok_and(|size| size <= crate::mux::layout::MAX_FILE_BYTES),
        "the saved layout is {size} bytes, far more than any real one"
    );
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    Layout::from_toml(&text)
}

/// Write `bytes` to `file`, replacing it, readable by this user only:
/// a layout lists the folders the user works in.
fn write_private(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    private(&mut options);
    let mut file = options.open(file)?;
    file.write_all(bytes)?;
    // On disk before it is moved into place: a power cut must not
    // leave an empty file under the real name.
    file.sync_all()
}

#[cfg(unix)]
fn private(options: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

#[cfg(not(unix))]
fn private(_options: &mut std::fs::OpenOptions) {}

/// Take the whole-file lock on `file` without waiting. False when
/// another process holds it. The kernel releases it when this
/// process ends, however it ends.
#[cfg(unix)]
#[expect(
    unsafe_code,
    reason = "the standard library has no non-blocking file lock; this is the one call to flock"
)]
fn lock_now(file: &std::fs::File) -> std::io::Result<bool> {
    use std::os::fd::AsRawFd;
    // SAFETY: `flock` on a file descriptor this function borrows.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(true);
    }
    let error = std::io::Error::last_os_error();
    if error.kind() == std::io::ErrorKind::WouldBlock {
        Ok(false)
    } else {
        Err(error)
    }
}

/// No lock is taken here yet: every Flux thinks it owns the session,
/// and the last to save wins. Flux does not ship for this platform.
#[cfg(not(unix))]
fn lock_now(_file: &std::fs::File) -> std::io::Result<bool> {
    Ok(true)
}

/// Remove `file`; its absence is fine, any other failure is logged.
fn remove(file: &Path) {
    match std::fs::remove_file(file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::error!("could not remove {}: {e}", file.display()),
    }
}
