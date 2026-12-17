//! Fakes and builders the mux tests share: a PTY and a domain that
//! start nothing, panes and muxes made from them, and shell markers.

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use anyhow::Result;

use flux_input::InputEditor;
use flux_terminal::pty::{PtyEvent, WakeCallback};
use flux_terminal::state::TerminalState;
use flux_terminal::{Domain, DomainId, Pty, SpawnSpec};
use flux_types::ResolvedTheme;

use crate::{MuxState, NewPane, Pane};

struct FakePty {
    written: Vec<u8>,
    cols: u16,
}

impl Pty for FakePty {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        self.written.extend_from_slice(data);
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        Vec::new()
    }
    fn resize(&mut self, cols: u16, _rows: u16) -> Result<()> {
        self.cols = cols;
        Ok(())
    }
}

pub(super) struct FakeDomain {
    pub(super) id: DomainId,
    pub(super) spawned: Arc<AtomicU16>,
    /// Every spec it was asked to start, in order.
    pub(super) specs: Arc<std::sync::Mutex<Vec<SpawnSpec>>>,
}

impl Domain for FakeDomain {
    fn spawn_pane(
        &self,
        spec: &SpawnSpec,
        cols: u16,
        _rows: u16,
        _wake: WakeCallback,
    ) -> Result<Box<dyn Pty + Send>> {
        self.specs.lock().unwrap().push(spec.clone());
        self.spawned.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakePty {
            written: Vec::new(),
            cols,
        }))
    }
    fn id(&self) -> DomainId {
        self.id
    }
    fn name(&self) -> &'static str {
        "fake"
    }
}

/// A PTY whose writes land in a shared buffer the test can read,
/// or fail on demand.
struct RecordingPty {
    written: Arc<std::sync::Mutex<Vec<u8>>>,
    fail: bool,
}

impl Pty for RecordingPty {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        if self.fail {
            anyhow::bail!("pty closed");
        }
        self.written.lock().unwrap().extend_from_slice(data);
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        Vec::new()
    }
    fn resize(&mut self, _cols: u16, _rows: u16) -> Result<()> {
        if self.fail {
            anyhow::bail!("pty closed");
        }
        Ok(())
    }
}

pub(super) fn recording_pane(fail: bool) -> (Pane, Arc<std::sync::Mutex<Vec<u8>>>) {
    let written = Arc::new(std::sync::Mutex::new(Vec::new()));
    let pty = Box::new(RecordingPty {
        written: written.clone(),
        fail,
    });
    let pane = Pane::new(7, 0, pty, term(), InputEditor::new());
    (pane, written)
}

/// A PTY that takes what is written to it and says nothing.
pub(super) fn recording_pty() -> Box<dyn Pty + Send> {
    Box::new(RecordingPty {
        written: Arc::default(),
        fail: false,
    })
}

pub(super) fn sent(written: &Arc<std::sync::Mutex<Vec<u8>>>) -> String {
    String::from_utf8(written.lock().unwrap().clone()).unwrap()
}

fn term() -> TerminalState {
    TerminalState::new(80, 24, 100, ResolvedTheme::default())
}

pub(super) fn wake() -> WakeCallback {
    Box::new(|| {})
}

/// The shell, in domain `domain_id`, at `cols` x `rows`.
pub(super) fn seed(domain_id: DomainId, cols: u16, rows: u16) -> NewPane {
    NewPane {
        domain_id,
        spec: SpawnSpec::default(),
        cols,
        rows,
        wake: wake(),
        terminal: term(),
        input: InputEditor::new(),
    }
}

pub(super) fn mux_with_tabs(n: usize) -> MuxState {
    let mut mux = MuxState::new();
    mux.add_domain(Box::new(FakeDomain {
        id: 0,
        spawned: Arc::new(AtomicU16::new(0)),
        specs: Arc::default(),
    }));
    for _ in 0..n {
        mux.create_tab(seed(0, 80, 24)).unwrap();
    }
    mux
}

pub(super) const RUN: &[u8] = b"\x1b]133;A\x1b\\\x1b]133;B\x1b\\\x1b]133;C\x1b\\";

pub(super) fn done(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

pub(super) fn feed(mux: &mut MuxState, tab: usize, bytes: &[u8]) {
    let pane = mux.tabs[tab].focused_pane_mut().unwrap();
    pane.terminal
        .process_bytes(bytes, std::time::Instant::now());
    mux.track_activity();
}

/// A small generator for the generated tests (xorshift): the same
/// numbers on every run from the same seed, so a failure can be run
/// again.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    /// A number below `n`, which is not 0.
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n).unwrap()).unwrap()
    }

    /// Forward or back.
    pub(super) fn step(&mut self) -> i32 {
        if self.below(2) == 0 { 1 } else { -1 }
    }
}
