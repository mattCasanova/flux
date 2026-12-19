//! Fakes and builders the mux tests share: a PTY and a domain that
//! start nothing, panes and muxes made from them, and shell markers.

use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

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
    pub(super) specs: Arc<Mutex<Vec<SpawnSpec>>>,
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

/// Which writes a [`RecordingPty`] fails, as a closed PTY does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refuse {
    Nothing,
    Every,
    /// A lone `\r` only: a submit's line goes, its Enter does not.
    Enter,
}

/// What a [`RecordingPty`] was sent, for the test to read.
pub(super) type Written = Arc<Mutex<Vec<u8>>>;

/// A PTY whose writes land in a shared buffer the test can read,
/// or fail as the test says.
struct RecordingPty {
    written: Written,
    refuse: Arc<Mutex<Refuse>>,
}

impl Pty for RecordingPty {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        let refuse = *self.refuse.lock().unwrap();
        match refuse {
            Refuse::Every => anyhow::bail!("pty closed"),
            Refuse::Enter if data == b"\r" => anyhow::bail!("pty closed"),
            Refuse::Enter | Refuse::Nothing => {}
        }
        self.written.lock().unwrap().extend_from_slice(data);
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        Vec::new()
    }
    fn resize(&mut self, _cols: u16, _rows: u16) -> Result<()> {
        if *self.refuse.lock().unwrap() == Refuse::Every {
            anyhow::bail!("pty closed");
        }
        Ok(())
    }
}

pub(super) fn recording_pane(fail: bool) -> (Pane, Written) {
    let (pane, written, _) = refusing_pane(if fail { Refuse::Every } else { Refuse::Nothing });
    (pane, written)
}

/// A pane whose PTY fails the writes `refuse` names, and what says
/// so, for the test to change.
pub(super) fn refusing_pane(refuse: Refuse) -> (Pane, Written, Arc<Mutex<Refuse>>) {
    let written = Arc::new(Mutex::new(Vec::new()));
    let refuse = Arc::new(Mutex::new(refuse));
    let pty = Box::new(RecordingPty {
        written: written.clone(),
        refuse: refuse.clone(),
    });
    let pane = Pane::new(7, 0, pty, term(), InputEditor::new());
    (pane, written, refuse)
}

/// A PTY that takes what is written to it and says nothing.
pub(super) fn recording_pty() -> Box<dyn Pty + Send> {
    Box::new(RecordingPty {
        written: Arc::default(),
        refuse: Arc::new(Mutex::new(Refuse::Nothing)),
    })
}

pub(super) fn sent(written: &Written) -> String {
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
    counted_mux(n).0
}

/// A mux of `n` tabs of one shell, as [`mux_with_tabs`] makes, and
/// how many shells its one domain has been asked to start.
pub(super) fn counted_mux(n: usize) -> (MuxState, Arc<AtomicU16>) {
    let spawned = Arc::new(AtomicU16::new(0));
    let mut mux = MuxState::new();
    mux.add_domain(Box::new(FakeDomain {
        id: 0,
        spawned: spawned.clone(),
        specs: Arc::default(),
    }));
    for _ in 0..n {
        mux.create_tab(seed(0, 80, 24)).unwrap();
    }
    (mux, spawned)
}

pub(super) const RUN: &[u8] = b"\x1b]133;A\x1b\\\x1b]133;B\x1b\\\x1b]133;C\x1b\\";

pub(super) fn done(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

/// Feed `bytes` to tab `tab`'s focused pane, then track activity:
/// the panes it says ended.
pub(super) fn feed(mux: &mut MuxState, tab: usize, bytes: &[u8]) -> Vec<flux_terminal::PaneId> {
    let pane = mux.tabs[tab].focused_pane_mut().unwrap();
    pane.terminal
        .process_bytes(bytes, std::time::Instant::now());
    mux.track_activity()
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
