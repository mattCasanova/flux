//! Fake shells for the harness: what each was sent, what it has to
//! say, and a domain that hands them out or turns a spawn down.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use flux_terminal::pty::{PtyEvent, WakeCallback};
use flux_terminal::{Domain, DomainId, Pty};

/// One fake shell: what was written to it, output waiting to be read
/// from it, and whether it claims to be in key-reading mode.
#[derive(Clone, Default)]
pub(super) struct Shell {
    pub(super) written: Arc<Mutex<Vec<u8>>>,
    pub(super) pending: Arc<Mutex<Vec<PtyEvent>>>,
    raw: Arc<AtomicBool>,
    /// Every size the app told this shell to take.
    pub(super) resizes: Arc<Mutex<Vec<(u16, u16)>>>,
    /// What it was asked to run, and where.
    pub(super) spec: flux_terminal::SpawnSpec,
    /// The program in front in it, when that is not the shell.
    pub(super) in_front: Arc<Mutex<Option<String>>>,
}

impl Pty for Shell {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        self.written.lock().unwrap().extend_from_slice(data);
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        std::mem::take(&mut *self.pending.lock().unwrap())
    }
    fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.resizes.lock().unwrap().push((cols, rows));
        Ok(())
    }
    fn is_raw_mode(&self) -> bool {
        self.raw.load(Ordering::SeqCst)
    }
    fn foreground_process_name(&self) -> Option<String> {
        self.in_front.lock().unwrap().clone()
    }
}

/// Which spawns the fake domain turns down.
#[derive(Clone, Default, PartialEq)]
pub(super) enum Refuse {
    #[default]
    Nothing,
    /// A shell asked to start in this folder (one that exists but
    /// cannot be entered, say).
    Folder(std::path::PathBuf),
    Everything,
}

/// Hands out fake shells and remembers them in spawn order.
pub(super) struct Shells {
    pub(super) spawned: Arc<Mutex<Vec<Shell>>>,
    pub(super) refuse: Arc<Mutex<Refuse>>,
    /// Set to make the shells started from here plain ones, which
    /// mark no prompt.
    pub(super) plain: Arc<AtomicBool>,
}

impl Domain for Shells {
    fn spawn_pane(
        &self,
        spec: &flux_terminal::SpawnSpec,
        _cols: u16,
        _rows: u16,
        _wake: WakeCallback,
    ) -> Result<Box<dyn Pty + Send>> {
        // As the local domain does: a folder that is not there is
        // refused, not quietly swapped for another.
        if let Some(folder) = &spec.cwd
            && !folder.is_dir()
        {
            anyhow::bail!("cannot start in {}: not a folder", folder.display());
        }
        match &*self.refuse.lock().unwrap() {
            Refuse::Everything => anyhow::bail!("no shells today"),
            Refuse::Folder(folder) if spec.cwd.as_ref() == Some(folder) => {
                anyhow::bail!("cannot enter {}", folder.display())
            }
            _ => {}
        }
        let shell = Shell {
            spec: spec.clone(),
            ..Shell::default()
        };
        self.spawned.lock().unwrap().push(shell.clone());
        Ok(Box::new(shell))
    }
    fn id(&self) -> DomainId {
        0
    }
    fn name(&self) -> &'static str {
        "test"
    }
    fn shell_marks_prompts(&self) -> bool {
        !self.plain.load(Ordering::SeqCst)
    }
}
