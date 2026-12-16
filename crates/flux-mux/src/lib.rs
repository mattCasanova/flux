//! Mux state — tabs, panes, and the split tree (#40, v0.4).
//!
//! A crate of its own so that the model cannot come to depend on the
//! window or the renderer: it needs only the terminal, the input
//! editor and plain geometry.
//!
//! The App owns a `MuxState`; every keystroke, PTY read, and render
//! goes through the focused pane of the current tab. A tab holds a
//! binary tree of panes (`WezTerm`'s shape): leaves are shells, inner
//! nodes are splits with an axis and a ratio. Viewports are computed
//! by walking the tree over the content rectangle.

use anyhow::{Context, Result};

pub mod layout;
pub use layout::{Layout, NodeLayout, TabLayout};

use flux_input::InputEditor;
use flux_terminal::pty::WakeCallback;
use flux_terminal::state::TerminalState;
use flux_terminal::{Domain, DomainId, PaneId, Pty, SpawnSpec};
use flux_types::Rect;
use flux_types::num;

/// A single shell instance: its PTY connection and terminal state.
pub struct Pane {
    /// The pane's id, unlike any other pane's in the session.
    pub id: PaneId,
    /// Which domain runs this pane; read once there is more than one.
    pub domain_id: DomainId,
    /// The connection to the pane's shell: writes go to it, its output
    /// is read from it.
    pub pty: Box<dyn Pty + Send>,
    /// The pane's screen and scrollback, built from what the shell prints.
    pub terminal: TerminalState,
    /// This pane's own input editor — every pane is a full mini
    /// terminal with its own bar (per-split input, dogfood 08-15).
    pub input: InputEditor,
    /// Pixel rectangle this pane paints into (grid + its input bar).
    pub viewport: Rect,
    /// Chrome state at the last layout: (`alt_screen`, `input_lines`).
    /// Layout re-runs when either changes for this pane.
    pub chrome: (bool, usize),
    /// When this pane's program last wrote anything. Drives the
    /// working / waiting distinction in the sidebar.
    pub last_output: Option<std::time::Instant>,
    /// When the user last sent this pane anything (a key, a paste, a
    /// mouse event, a resize). Output that follows at once is the
    /// program answering — an echo, a repaint — not it working.
    pub last_input: Option<std::time::Instant>,
    /// When this pane's program last wrote anything at all, echoes
    /// included. Times the look-up of a newly started program's name.
    pub last_byte: Option<std::time::Instant>,
    /// Last title this pane's program set via OSC 0/2. Kept per pane
    /// so a title set while the pane was unfocused is there when it
    /// is focused.
    pub title: Option<String>,
    /// The title a running command gave the pane, and when that
    /// command started: it stands only while that command runs.
    pub command_title: Option<(String, std::time::Instant)>,
    /// The state the pane's program last reported (OSC 7501), to
    /// tell when it changes.
    pub said: Option<flux_terminal::status::State>,
    /// The program in front when the pane's program was reporting,
    /// once it could be named: when another is in front, the one that
    /// spoke is gone and its word with it.
    pub said_by: Option<String>,
    /// The folder this pane's shell was asked to start in, if one
    /// was. Stands in for the shell's own report until it makes one,
    /// so a layout saved just after a restore still knows the folder.
    pub start_dir: Option<std::path::PathBuf>,
}

/// A running program counts as waiting once it has been silent this
/// long (and is reading keys).
///
/// Longer than the repaint interval of
/// the usual periodic programs (`top` 1s, `htop` 1.5s, `watch` 2s),
/// so those read as working instead of flickering between the two.
pub const QUIET_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

/// Output this soon after the user's own input is taken as the answer
/// to it — the echo of a key, the repaint after a resize.
pub const ECHO_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

/// A program started by the shell takes a moment to become the
/// terminal's foreground; its name is looked up again this long after
/// output, so a silent program (`sleep`, `ssh`) is named promptly.
pub const NAME_SETTLE: std::time::Duration = std::time::Duration::from_millis(200);

/// A title set this soon after a command starts is taken for the
/// shell's own (its "now running: …" title), not the program's.
pub const TITLE_SETTLE: std::time::Duration = std::time::Duration::from_millis(60);

/// Everything needed to start one pane: where and what to run, the
/// size to tell the shell, and the state the pane starts with (the
/// terminal carries config: theme, scrollback, blocks).
pub struct NewPane {
    /// The domain to start the shell in.
    pub domain_id: DomainId,
    /// What to run and where.
    pub spec: SpawnSpec,
    /// Width to tell the shell, in cells.
    pub cols: u16,
    /// Height to tell the shell, in cells.
    pub rows: u16,
    /// Wakes the event loop when the shell prints.
    pub wake: WakeCallback,
    /// The terminal state the pane starts with. Carries the config:
    /// theme, scrollback, blocks.
    pub terminal: TerminalState,
    /// The input editor the pane starts with.
    pub input: InputEditor,
}

/// What a pane's program is doing, as far as can be told from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// No command is running: the shell is at its prompt.
    AtPrompt,
    /// A command is running and producing output, or is not the kind
    /// that waits on keys (a build that is merely slow stays here).
    Working,
    /// A command is running, has the terminal in key-reading mode,
    /// and has been quiet for [`QUIET_AFTER`]: it is waiting for you.
    Waiting,
    /// The program says it has stopped for the person (OSC 7501
    /// `blocked`): it needs you, and why is in its report.
    Blocked,
    /// The program is running and says it has nothing going on (its
    /// own `idle`, `done` or `error`): an agent at its own prompt.
    Resting,
}

/// Classify a pane. `reading_keys` is the PTY in raw mode (no line
/// buffering or echo) — what an editor, a REPL or an agent sets, and a
/// compiler does not. `quiet_for` is the time since the last output.
#[must_use]
pub fn activity(
    executing: bool,
    reading_keys: bool,
    quiet_for: Option<std::time::Duration>,
) -> Activity {
    if !executing {
        return Activity::AtPrompt;
    }
    // Never having written anything counts as quiet from the start.
    let quiet = quiet_for.is_none_or(|quiet| quiet >= QUIET_AFTER);
    if reading_keys && quiet {
        Activity::Waiting
    } else {
        Activity::Working
    }
}

impl Pane {
    /// The folder this pane's shell is in: what the shell last
    /// reported, or, until it reports, where it was asked to start.
    #[must_use]
    pub fn folder(&self) -> Option<&std::path::Path> {
        self.terminal.cwd().or(self.start_dir.as_deref())
    }

    /// What this pane's program is doing at `now`.
    #[must_use]
    pub fn activity(&self, now: std::time::Instant) -> Activity {
        let executing = self.terminal.is_executing();
        // A program that says what it is doing is taken at its word;
        // the guess below is for the ones that say nothing.
        if executing && let Some(said) = self.terminal.program_status() {
            use flux_terminal::status::State;
            return match said.state {
                State::Blocked => Activity::Blocked,
                State::Working => Activity::Working,
                State::Idle | State::Done | State::Error => Activity::Resting,
            };
        }
        activity(
            executing,
            // Only worth a syscall when something is running.
            executing && self.pty.is_raw_mode(),
            self.last_output.map(|at| now.saturating_duration_since(at)),
        )
    }

    /// A program that reported its status and then died without a
    /// word (killed, or run by a script that carries on) leaves its
    /// last report behind. Here it is noticed: the program in front is
    /// no longer the one that was there while the reports came.
    ///
    /// Programs on the far side of `ssh` or `tmux` cannot be seen
    /// this way: their word stands until the command here ends.
    pub fn drop_status_of_a_program_that_left(&mut self) {
        if self.terminal.program_status().is_none() {
            self.said_by = None;
            return;
        }
        let in_front = self.pty.foreground_process_name();
        match (&self.said_by, in_front) {
            // Not yet named: a program just started is not at once
            // the terminal's foreground.
            (None, named) => self.said_by = named,
            (Some(spoke), Some(now)) if *spoke == now => {}
            (Some(_), _) => {
                self.terminal.forget_program_status();
                self.said_by = None;
            }
        }
    }

    /// The program wrote something at `now`.
    ///
    /// It counts as activity unless it is the program answering the
    /// user: output right after their input, from a program that was
    /// quiet until then (a key echoed by an editor or an idle agent).
    /// A program already at work stays at work however much is typed
    /// at it.
    pub fn note_output(&mut self, now: std::time::Instant) {
        self.last_byte = Some(now);
        let since = |at: std::time::Instant| now.saturating_duration_since(at);
        let just_typed = self.last_input.is_some_and(|at| since(at) < ECHO_WINDOW);
        let was_quiet = self.last_output.is_none_or(|at| since(at) >= QUIET_AFTER);
        if !(just_typed && was_quiet) {
            self.last_output = Some(now);
        }
    }

    /// The next moment the sidebar's picture of this pane can change
    /// with no event to prompt it: shortly after output, when the
    /// program the shell just started has become the foreground and
    /// can be named; and later, when a program that stays silent
    /// turns from working to waiting. `None` when neither lies ahead.
    #[must_use]
    pub fn next_sidebar_change(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        if !self.terminal.is_executing() {
            return None;
        }
        // The name follows any byte (the shell's own "command started"
        // marker included, even when it came as the answer to Enter);
        // quiet is counted from the last real activity.
        let name = self.last_byte.map(|at| at + NAME_SETTLE);
        let quiet = self.last_output.map(|at| at + QUIET_AFTER);
        [name, quiet]
            .into_iter()
            .flatten()
            .filter(|at| *at > now)
            .min()
    }
}

impl Pane {
    /// Send bytes to the shell. Returns false when the write failed.
    ///
    /// A failed write means the PTY is gone or wedged — the keystroke
    /// is lost either way, so it is logged (with the pane and size, not
    /// the bytes: they may be a password) rather than dropped in
    /// silence. The pane itself is closed by the PTY's `Exited` event.
    pub fn send(&mut self, bytes: &[u8]) -> bool {
        self.last_input = Some(std::time::Instant::now());
        self.reply(bytes)
    }

    /// Write bytes that are not the user's doing — the terminal's own
    /// answers to a program's queries. Same as [`Pane::send`], but
    /// does not count as input.
    pub fn reply(&mut self, bytes: &[u8]) -> bool {
        match self.pty.write(bytes) {
            Ok(()) => true,
            Err(e) => {
                log::warn!(
                    "pane {}: PTY write of {} bytes failed: {e:#}",
                    self.id,
                    bytes.len()
                );
                false
            }
        }
    }

    /// Send text as one paste: wrapped in bracketed-paste markers when
    /// the program on the other end asked for them, raw otherwise.
    pub fn paste(&mut self, text: &str) -> bool {
        if !self.terminal.is_bracketed_paste() {
            return self.send(text.as_bytes());
        }
        self.send(b"\x1b[200~") && self.send(text.as_bytes()) && self.send(b"\x1b[201~")
    }

    /// Submit a command line from the input editor and accept it.
    ///
    /// Multi-line buffers must reach the shell as ONE unit. Raw
    /// embedded `\n` is one accept-line per line in zle, which
    /// shatters loops into per-line parse errors. Bracketed paste
    /// loads the whole block into the shell's edit buffer; the
    /// trailing `\r` then accepts it in a single parse.
    pub fn submit(&mut self, line: &str) -> bool {
        let sent = if line.contains('\n') {
            self.paste(line)
        } else {
            self.send(line.as_bytes())
        };
        sent && self.send(b"\r")
    }

    /// Resize the terminal grid and tell the shell. A failed PTY
    /// resize leaves the program drawing for the old size — logged.
    pub fn resize_grid(&mut self, cols: usize, rows: usize) {
        // The repaint a resize provokes is an answer, not work.
        self.last_input = Some(std::time::Instant::now());
        // A size the terminal refuses (it has logged why) is not
        // told to the shell either: the two must agree.
        if !self.terminal.resize(cols, rows) {
            return;
        }
        if let Err(e) = self
            .pty
            .resize(num::u16_from_usize(cols), num::u16_from_usize(rows))
        {
            log::warn!(
                "pane {}: PTY resize to {cols}x{rows} failed: {e:#}",
                self.id
            );
        }
    }
}

/// Which way a split divides its space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitAxis {
    /// Panes side by side (left | right).
    Horizontal,
    /// Panes stacked (top / bottom).
    Vertical,
}

/// The pane tree: leaves are shells, inner nodes split their space
/// between two children at `ratio` (first child's share, 0..1).
#[derive(Debug)]
pub enum PaneNode {
    /// One pane.
    Leaf(Box<Pane>),
    /// No panes at all: the tab shows one of Flux's own pages.
    Page(Page),
    /// Two sub-trees sharing this node's space.
    Split {
        /// Side by side or stacked.
        axis: SplitAxis,
        /// The first child's share of the space, between 0 and 1.
        ratio: f32,
        /// The left or top child.
        first: Box<Self>,
        /// The right or bottom child.
        second: Box<Self>,
    },
}

/// A page a tab can show in place of panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// The settings page.
    Settings,
}

/// Gap between split panes, in pixels. A divider line is drawn down
/// its middle, and so is the border of the pane in focus: half the
/// gap is the room between that line and each pane's text.
pub const SPLIT_GUTTER: f32 = 14.0;

impl PaneNode {
    /// Assign a viewport to every leaf by walking the tree over
    /// `available`. Split children are separated by `SPLIT_GUTTER`.
    pub fn layout(&mut self, available: Rect) {
        match self {
            Self::Leaf(pane) => pane.viewport = available,
            Self::Page(_) => {}
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (a, b) = split_rect(available, *axis, *ratio);
                first.layout(a);
                second.layout(b);
            }
        }
    }

    /// Divider line rectangles between split children (for drawing),
    /// in the same coordinates as the last `layout`.
    pub fn dividers(&self, available: Rect, out: &mut Vec<Rect>) {
        if let Self::Split {
            axis,
            ratio,
            first,
            second,
        } = self
        {
            let (a, b) = split_rect(available, *axis, *ratio);
            out.push(match axis {
                SplitAxis::Horizontal => {
                    Rect::new(a.x + a.width, a.y, b.x - (a.x + a.width), a.height)
                }
                SplitAxis::Vertical => {
                    Rect::new(a.x, a.y + a.height, a.width, b.y - (a.y + a.height))
                }
            });
            first.dividers(a, out);
            second.dividers(b, out);
        }
    }

    /// Every pane in the tree, first child before second.
    #[must_use]
    pub fn panes(&self) -> Vec<&Pane> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    /// Every pane in the tree, mutable, first child before second.
    pub fn panes_mut(&mut self) -> Vec<&mut Pane> {
        let mut out = Vec::new();
        self.collect_mut(&mut out);
        out
    }

    fn collect<'a>(&'a self, out: &mut Vec<&'a Pane>) {
        match self {
            Self::Leaf(pane) => out.push(&**pane),
            Self::Page(_) => {}
            Self::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    fn collect_mut<'a>(&'a mut self, out: &mut Vec<&'a mut Pane>) {
        match self {
            Self::Leaf(pane) => out.push(&mut **pane),
            Self::Page(_) => {}
            Self::Split { first, second, .. } => {
                first.collect_mut(out);
                second.collect_mut(out);
            }
        }
    }

    /// The pane with this id, if it is in the tree.
    #[must_use]
    pub fn find(&self, id: PaneId) -> Option<&Pane> {
        self.panes().into_iter().find(|p| p.id == id)
    }

    /// The pane with this id, mutable, if it is in the tree.
    pub fn find_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes_mut().into_iter().find(|p| p.id == id)
    }

    /// Replace this leaf with a split holding it (first = left/top)
    /// and `new_pane` (second = right/bottom). Caller guarantees `self`
    /// is a leaf (see `split_at`).
    fn split_this_leaf(&mut self, axis: SplitAxis, new_pane: Pane) {
        debug_assert!(matches!(self, Self::Leaf(_)));
        let old = std::mem::replace(self, Self::Leaf(Box::new(dummy_pane())));
        *self = Self::Split {
            axis,
            ratio: 0.5,
            first: Box::new(old),
            second: Box::new(Self::Leaf(Box::new(new_pane))),
        };
    }

    /// Whether a pane with this id is in the tree.
    #[must_use]
    pub fn contains(&self, id: PaneId) -> bool {
        self.find(id).is_some()
    }

    /// Remove leaf `id`; its sibling takes the parent's place. Returns
    /// the removed pane, or None if `id` is the root leaf (a tab can't
    /// be emptied this way) or not present.
    pub fn remove_leaf(&mut self, id: PaneId) -> Option<Pane> {
        match self {
            Self::Leaf(_) | Self::Page(_) => None,
            Self::Split { first, second, .. } => {
                let (removed, keep) = if let Some(pane) = first.take_if_leaf(id) {
                    (pane, second)
                } else if let Some(pane) = second.take_if_leaf(id) {
                    (pane, first)
                } else {
                    return first.remove_leaf(id).or_else(|| second.remove_leaf(id));
                };
                let keep = std::mem::replace(keep, Box::new(Self::Leaf(Box::new(dummy_pane()))));
                *self = *keep;
                Some(*removed)
            }
        }
    }

    /// If this node is the leaf holding pane `id`, take the pane out,
    /// leaving a placeholder for the caller to drop.
    fn take_if_leaf(&mut self, id: PaneId) -> Option<Box<Pane>> {
        match self {
            Self::Leaf(pane) if pane.id == id => {
                Some(std::mem::replace(pane, Box::new(dummy_pane())))
            }
            Self::Leaf(_) | Self::Split { .. } | Self::Page(_) => None,
        }
    }

    /// Ids of all panes, in layout order (left→right, top→bottom
    /// within splits).
    #[must_use]
    pub fn ids(&self) -> Vec<PaneId> {
        self.panes().iter().map(|p| p.id).collect()
    }
}

/// Split `r` along `axis` at `ratio`, leaving `SPLIT_GUTTER` between.
fn split_rect(r: Rect, axis: SplitAxis, ratio: f32) -> (Rect, Rect) {
    let g = SPLIT_GUTTER;
    match axis {
        SplitAxis::Horizontal => {
            let w = ((r.width - g) * ratio).max(0.0);
            (
                Rect::new(r.x, r.y, w, r.height),
                Rect::new(r.x + w + g, r.y, (r.width - w - g).max(0.0), r.height),
            )
        }
        SplitAxis::Vertical => {
            let h = ((r.height - g) * ratio).max(0.0);
            (
                Rect::new(r.x, r.y, r.width, h),
                Rect::new(r.x, r.y + h + g, r.width, (r.height - h - g).max(0.0)),
            )
        }
    }
}

/// A placeholder leaf used only mid-mutation; never observable.
fn dummy_pane() -> Pane {
    struct NoPty;
    impl Pty for NoPty {
        fn write(&mut self, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn read_events(&self) -> Vec<flux_terminal::pty::PtyEvent> {
            Vec::new()
        }
        fn resize(&mut self, _: u16, _: u16) -> Result<()> {
            Ok(())
        }
    }
    Pane {
        id: PaneId::MAX,
        domain_id: 0,
        pty: Box::new(NoPty),
        terminal: TerminalState::new(1, 1, 0, flux_types::ResolvedTheme::default()),
        input: InputEditor::new(),
        viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
        chrome: (false, 1),
        last_output: None,
        last_input: None,
        last_byte: None,
        title: None,
        command_title: None,
        said: None,
        said_by: None,
        start_dir: None,
    }
}

/// A workspace: a pane tree plus which pane has focus.
#[derive(Debug)]
pub struct Tab {
    /// Stable identity: a tab keeps it when others close or move.
    pub id: u64,
    /// The tab's pane tree, or the page it shows.
    pub root: PaneNode,
    /// Id of the pane with focus.
    pub focus: PaneId,
    /// Something happened here while the tab was in the background.
    /// Cleared when the tab is shown.
    pub attention: Option<Attention>,
    /// The pane shown alone over the whole tab, its siblings hidden
    /// but alive. Only ever the focused pane: anything that moves
    /// focus or reshapes the tree clears it. Read through
    /// [`Tab::is_zoomed`], never directly.
    zoomed: Option<PaneId>,
    /// The rect the tree was last laid out over, so leaving zoom can
    /// restore every pane's place without the window's help.
    content: Rect,
}

/// What happened in a background tab, most important last: a later,
/// lesser event never hides an earlier, greater one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attention {
    /// A command finished successfully (or with an unknown exit code).
    Finished,
    /// A program rang the bell — it wants you.
    Bell,
    /// A command finished with a non-zero exit code.
    Failed,
}

impl Tab {
    /// The page this tab shows, if it shows one and not panes.
    #[must_use]
    pub const fn page(&self) -> Option<Page> {
        match self.root {
            PaneNode::Page(page) => Some(page),
            PaneNode::Leaf(_) | PaneNode::Split { .. } => None,
        }
    }

    /// The title the focused pane's program set, if any.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.focused_pane()?.title.as_deref()
    }

    /// Record `event`, keeping whichever is more important.
    fn note(&mut self, event: Attention) {
        self.attention = self.attention.max(Some(event));
    }

    /// The pane with focus. None on a page tab, which has no panes.
    #[must_use]
    pub fn focused_pane(&self) -> Option<&Pane> {
        self.root.find(self.focus)
    }

    /// The pane with focus, mutable. None on a page tab.
    pub fn focused_pane_mut(&mut self) -> Option<&mut Pane> {
        self.root.find_mut(self.focus)
    }

    /// True while the focused pane is shown alone.
    #[must_use]
    pub fn is_zoomed(&self) -> bool {
        self.zoom_target().is_some()
    }

    /// The zoomed pane's id, checked against the tree. A zoomed id
    /// that is not in the tab is a bug (every path that removes a
    /// pane ends zoom first): say so and treat the tab as not zoomed,
    /// so no caller is left with an empty pane list.
    fn zoom_target(&self) -> Option<PaneId> {
        let id = self.zoomed?;
        if self.root.contains(id) {
            Some(id)
        } else {
            debug_assert!(false, "zoomed pane {id} is not in its tab");
            log::error!("zoomed pane {id} is not in its tab; treating the tab as not zoomed");
            None
        }
    }

    /// Show the focused pane alone, or bring its siblings back.
    /// Returns false (and does nothing) in a tab with a single pane:
    /// there is nothing to hide.
    pub fn toggle_zoom(&mut self) -> bool {
        if self.is_zoomed() {
            self.unzoom();
            return true;
        }
        if matches!(self.root, PaneNode::Leaf(_) | PaneNode::Page(_)) {
            return false;
        }
        self.zoomed = Some(self.focus);
        self.layout(self.content);
        true
    }

    /// Leave zoom, if zoomed, and put every pane back in its place.
    pub fn unzoom(&mut self) {
        if self.zoomed.take().is_some() {
            self.layout(self.content);
        }
    }

    /// Give every visible pane its viewport inside `content`. Zoomed,
    /// the focused pane gets all of it and hidden panes keep the size
    /// they had, so their programs are not told to redraw for a
    /// screen nobody sees.
    pub fn layout(&mut self, content: Rect) {
        self.content = content;
        self.zoomed = self.zoom_target();
        match self.zoomed.and_then(|id| self.root.find_mut(id)) {
            Some(pane) => pane.viewport = content,
            None => self.root.layout(content),
        }
    }

    /// The room the tab's panes share, as last laid out.
    #[must_use]
    pub const fn content(&self) -> Rect {
        self.content
    }

    /// Divider lines between the visible panes: none while zoomed.
    #[must_use]
    pub fn dividers(&self) -> Vec<Rect> {
        let mut out = Vec::new();
        if !self.is_zoomed() {
            self.root.dividers(self.content, &mut out);
        }
        out
    }

    /// The panes on screen: all of them, or the zoomed one alone.
    #[must_use]
    pub fn visible_panes(&self) -> Vec<&Pane> {
        match self.zoom_target().and_then(|id| self.root.find(id)) {
            Some(pane) => vec![pane],
            None => self.root.panes(),
        }
    }

    /// The panes on screen, mutable: all of them, or the zoomed one alone.
    pub fn visible_panes_mut(&mut self) -> Vec<&mut Pane> {
        match self.zoom_target() {
            Some(id) => self.root.find_mut(id).into_iter().collect(),
            None => self.root.panes_mut(),
        }
    }

    /// How many panes zoom is hiding.
    #[must_use]
    pub fn hidden_panes(&self) -> usize {
        if self.is_zoomed() {
            // Zoomed means the tree holds the zoomed pane, so >= 1.
            self.root.panes().len() - 1
        } else {
            0
        }
    }

    /// Move focus to the pane whose viewport is nearest in `direction`
    /// from the focused pane's center. Returns true if focus moved.
    ///
    /// Leaves zoom first: the neighbors come back and focus moves
    /// among them, as it would have before zooming.
    pub fn focus_direction(&mut self, dx: i32, dy: i32) -> bool {
        self.unzoom();
        let Some(cur) = self.focused_pane() else {
            return false;
        };
        let (cx, cy) = center(cur.viewport);
        let mut best: Option<(f32, PaneId)> = None;
        for pane in self.root.panes() {
            if pane.id == self.focus {
                continue;
            }
            let (px, py) = center(pane.viewport);
            let (ox, oy) = (px - cx, py - cy);
            // Must lie in the requested direction.
            let along = ox * num::f32_from_i32(dx) + oy * num::f32_from_i32(dy);
            if along <= 0.0 {
                continue;
            }
            let across = if dx != 0 { oy.abs() } else { ox.abs() };
            let score = along + across * 2.0;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, pane.id));
            }
        }
        if let Some((_, id)) = best {
            self.focus = id;
            true
        } else {
            false
        }
    }
}

const fn center(r: Rect) -> (f32, f32) {
    (r.x + r.width * 0.5, r.y + r.height * 0.5)
}

/// All tabs, the focus, and the domains panes can spawn in.
pub struct MuxState {
    /// Every tab, in sidebar order.
    pub tabs: Vec<Tab>,
    /// Index into `tabs` of the tab on screen.
    pub current_tab: usize,
    /// The shell tab that was in front when a page was opened: where
    /// leaving the page goes back to. A tab's id, so it holds while
    /// other tabs come and go.
    behind_page: Option<u64>,
    domains: Vec<Box<dyn Domain>>,
    next_pane_id: PaneId,
    next_tab_id: u64,
}

impl Default for MuxState {
    fn default() -> Self {
        Self::new()
    }
}

impl MuxState {
    /// A mux with no tabs and no domains.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            current_tab: 0,
            behind_page: None,
            domains: Vec::new(),
            next_pane_id: 0,
            next_tab_id: 0,
        }
    }

    /// Register a domain (its id comes from the domain itself).
    pub fn add_domain(&mut self, domain: Box<dyn Domain>) {
        self.domains.push(domain);
    }

    fn spawn_pane(&mut self, new: NewPane) -> Result<Pane> {
        let NewPane {
            domain_id,
            spec,
            cols,
            rows,
            wake,
            terminal,
            input,
        } = new;
        let domain = self
            .domains
            .iter()
            .find(|d| d.id() == domain_id)
            .with_context(|| format!("no domain with id {domain_id}"))?;
        let pty = domain.spawn_pane(&spec, cols, rows, wake)?;
        let pane = Pane {
            id: self.next_pane_id,
            domain_id,
            pty,
            terminal,
            input,
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
            chrome: (false, 1),
            last_output: None,
            last_input: None,
            last_byte: None,
            title: None,
            command_title: None,
            said: None,
            said_by: None,
            start_dir: spec.cwd,
        };
        self.next_pane_id += 1;
        Ok(pane)
    }

    /// Start `new` and wrap it in a new tab, which takes focus.
    ///
    /// # Errors
    ///
    /// If `new` names a domain this mux does not have, or that domain
    /// cannot start the pane. No tab is added then.
    pub fn create_tab(&mut self, new: NewPane) -> Result<&mut Tab> {
        let pane = self.spawn_pane(new)?;
        let tab = Tab {
            id: self.next_tab_id,
            focus: pane.id,
            root: PaneNode::Leaf(Box::new(pane)),
            attention: None,
            zoomed: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
        };
        self.next_tab_id += 1;
        self.tabs.push(tab);
        self.current_tab = self.tabs.len() - 1;
        self.tabs
            .last_mut()
            .context("the tab just added is not there")
    }

    /// Show `page`: go to the tab that already shows it, or open one
    /// at the end. Either way that tab is the one in front.
    pub fn open_page(&mut self, page: Page) {
        // Remember the shell this was opened from. Opening the page
        // again while on a page keeps the first answer.
        if let Some(tab) = self.focused_tab().filter(|tab| tab.page().is_none()) {
            self.behind_page = Some(tab.id);
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.page() == Some(page)) {
            self.current_tab = index;
            self.mark_current_seen();
            return;
        }
        self.tabs.push(Tab {
            id: self.next_tab_id,
            // A page has no pane to focus; this id is never a pane's.
            focus: PaneId::MAX,
            root: PaneNode::Page(page),
            attention: None,
            zoomed: None,
            content: Rect::new(0.0, 0.0, 0.0, 0.0),
        });
        self.next_tab_id += 1;
        self.current_tab = self.tabs.len() - 1;
    }

    /// The shell tab to fall back on when a page is in front: the one
    /// the page was opened from if it is still there, else the shell
    /// tab before the one in front, else the first there is. `None`
    /// when no tab holds a shell.
    #[must_use]
    pub fn shell_behind(&self) -> Option<usize> {
        let shell = |tab: &Tab| tab.page().is_none();
        let remembered = self
            .behind_page
            .and_then(|id| self.tabs.iter().position(|tab| tab.id == id && shell(tab)));
        let before = self.tabs.iter().take(self.current_tab).rposition(shell);
        remembered
            .or(before)
            .or_else(|| self.tabs.iter().position(shell))
    }

    /// The shell tab in front, or the one to fall back on while a
    /// page is: the tab whose folder a new tab opens in, and the one
    /// a saved layout calls current.
    #[must_use]
    pub fn front_shell_tab(&self) -> Option<usize> {
        match self.focused_tab() {
            Some(tab) if tab.page().is_none() => Some(self.current_tab),
            _ => self.shell_behind(),
        }
    }

    /// True when no tab holds a shell any more: nothing, or pages
    /// only. The window's work is done.
    #[must_use]
    pub fn no_shells_left(&self) -> bool {
        self.tabs.iter().all(|tab| tab.page().is_some())
    }

    /// Split the focused pane of the current tab along `axis`; the new
    /// shell goes right/below and takes focus. Returns the new pane id.
    ///
    /// # Errors
    ///
    /// If there is no tab in front or it shows a page, so there is no
    /// pane to split; or if the new pane does not start (see
    /// [`Self::create_tab`]). The tab is left as it was.
    pub fn split_focused(&mut self, axis: SplitAxis, new: NewPane) -> Result<PaneId> {
        anyhow::ensure!(
            self.focused_tab().is_some_and(|tab| tab.page().is_none()),
            "the tab in front has no pane to split"
        );
        let target = self
            .focused_tab()
            .map(|t| t.focus)
            .context("no focused pane to split")?;
        let pane = self.spawn_pane(new)?;
        let new_id = pane.id;
        let tab = self.tabs.get_mut(self.current_tab).context("no tab")?;
        // The new pane must be seen, so a split ends zoom.
        tab.unzoom();
        split_at(&mut tab.root, target, axis, pane)?;
        tab.focus = new_id;
        Ok(new_id)
    }

    /// Close the focused pane of the current tab. Returns true when the
    /// tab is now empty (caller closes the tab instead).
    pub fn close_focused_pane(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.current_tab) else {
            return false;
        };
        let focus = tab.focus;
        if matches!(tab.root, PaneNode::Leaf(_) | PaneNode::Page(_)) {
            return true;
        }
        // The zoomed pane is the focused one, and it is going away.
        tab.unzoom();
        // Focus a neighbor first: the pane after (or before) in layout order.
        let ids = tab.root.ids();
        let idx = ids.iter().position(|&i| i == focus).unwrap_or(0);
        let next = ids
            .get(idx + 1)
            .or_else(|| idx.checked_sub(1).and_then(|i| ids.get(i)))
            .copied();
        tab.root.remove_leaf(focus);
        if let Some(next) = next {
            tab.focus = next;
        } else if let Some(first) = tab.root.ids().first() {
            tab.focus = *first;
        }
        false
    }

    /// Remove the pane with `pane_id` from whichever tab holds it (its
    /// shell exited). Returns `Some(tab_index)` when that removal
    /// emptied the tab (caller closes it), `None` otherwise.
    pub fn remove_pane_anywhere(&mut self, pane_id: PaneId) -> Option<usize> {
        let (tab_idx, tab) = self
            .tabs
            .iter_mut()
            .enumerate()
            .find(|(_, t)| t.root.contains(pane_id))?;
        if matches!(&tab.root, PaneNode::Leaf(p) if p.id == pane_id) {
            return Some(tab_idx);
        }
        let ids = tab.root.ids();
        let idx = ids.iter().position(|&i| i == pane_id).unwrap_or(0);
        let neighbor = ids
            .get(idx + 1)
            .or_else(|| idx.checked_sub(1).and_then(|i| ids.get(i)))
            .copied();
        // A hidden pane's shell exiting leaves zoom alone; the zoomed
        // pane's own exit ends it.
        if tab.zoomed == Some(pane_id) {
            tab.unzoom();
        }
        tab.root.remove_leaf(pane_id);
        if matches!(tab.root, PaneNode::Leaf(_)) {
            // The last hidden pane is gone: nothing left to zoom over.
            tab.unzoom();
        }
        if tab.focus == pane_id {
            tab.focus = neighbor
                .or_else(|| tab.root.ids().first().copied())
                .unwrap_or(pane_id);
        }
        None
    }

    /// The focused pane of the tab on screen, if there is one.
    #[must_use]
    pub fn focused_pane(&self) -> Option<&Pane> {
        self.tabs
            .get(self.current_tab)
            .and_then(|tab| tab.focused_pane())
    }

    /// The focused pane of the tab on screen, mutable.
    pub fn focused_pane_mut(&mut self) -> Option<&mut Pane> {
        self.tabs
            .get_mut(self.current_tab)
            .and_then(|tab| tab.focused_pane_mut())
    }

    /// The tab on screen. None only when there are no tabs.
    #[must_use]
    pub fn focused_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current_tab)
    }

    /// The tab on screen, mutable.
    pub fn focused_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.current_tab)
    }

    /// Every pane in every tab, mutable — for draining PTYs.
    pub fn all_panes_mut(&mut self) -> Vec<(usize, &mut Pane)> {
        let mut out = Vec::new();
        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            for pane in tab.root.panes_mut() {
                out.push((idx, pane));
            }
        }
        out
    }

    /// Focus tab `index` (0-based). Out of range is a no-op. Returns
    /// true if the focus changed.
    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() && index != self.current_tab {
            self.current_tab = index;
            self.mark_current_seen();
            true
        } else {
            false
        }
    }

    /// Focus the next/previous tab, wrapping. `step` is +1 or -1.
    pub fn cycle_tab(&mut self, step: i32) -> bool {
        let n = self.tabs.len();
        if n < 2 {
            return false;
        }
        // Round the ring of tabs, either way.
        let (at, count) = (
            num::i64_from_usize(self.current_tab),
            num::i64_from_usize(n),
        );
        self.current_tab = num::usize_from_i64((at + i64::from(step)).rem_euclid(count));
        self.mark_current_seen();
        true
    }

    /// Remove tab `index`. Focus moves to the tab that took its slot
    /// (or the new last tab). Returns true when no shell remains in
    /// any tab (see [`Self::no_shells_left`]).
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            let closed = self.tabs.remove(index);
            let was_in_front = index == self.current_tab;
            match index.cmp(&self.current_tab) {
                std::cmp::Ordering::Less => self.current_tab -= 1,
                _ => {
                    self.current_tab = self.current_tab.min(self.tabs.len().saturating_sub(1));
                }
            }
            // A page closing goes back to the shell it was opened
            // from. A shell tab closing must not bring a page to the
            // front uninvited: the next tab in front is a shell, if
            // one is left.
            if was_in_front {
                let landed_on_page = self
                    .tabs
                    .get(self.current_tab)
                    .is_some_and(|tab| tab.page().is_some());
                let shell = if closed.page().is_some() {
                    self.shell_behind()
                } else if landed_on_page {
                    self.shell_before_current()
                } else {
                    None
                };
                if let Some(shell) = shell {
                    self.current_tab = shell;
                }
            }
            // Closing a tab can put a different one on screen.
            self.mark_current_seen();
        }
        self.no_shells_left()
    }

    /// The shell tab before the one in front, else the first there
    /// is.
    fn shell_before_current(&self) -> Option<usize> {
        let shell = |tab: &Tab| tab.page().is_none();
        self.tabs
            .iter()
            .take(self.current_tab)
            .rposition(shell)
            .or_else(|| self.tabs.iter().position(shell))
    }

    /// The tab on screen has been seen: whatever it was flagging is
    /// no longer news.
    fn mark_current_seen(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.current_tab) {
            tab.attention = None;
        }
    }

    /// Notice commands that finished since the last call. Run after
    /// PTY output has been processed. A command finishing in a
    /// background tab flags that tab ([`Attention::Finished`] or
    /// [`Attention::Failed`]); in the tab on screen it flags nothing —
    /// you watched it happen.
    pub fn track_activity(&mut self) {
        let current = self.current_tab;
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            let mut noted: Option<Attention> = None;
            for pane in tab.root.panes_mut() {
                // Drained for every tab, the one on screen included,
                // so nothing old is reported after a tab switch.
                // A program that reports finishing its work (an agent
                // done with a turn) is noted like a command that did.
                pane.drop_status_of_a_program_that_left();
                let says = pane.terminal.program_status().map(|said| said.state);
                if says != pane.said {
                    use flux_terminal::status::State;
                    let was_busy = matches!(pane.said, Some(State::Working | State::Blocked));
                    noted = noted.max(match says {
                        Some(State::Done) if was_busy => Some(Attention::Finished),
                        Some(State::Error) if was_busy => Some(Attention::Failed),
                        _ => None,
                    });
                    pane.said = says;
                }
                for code in pane.terminal.take_finished_commands() {
                    let failed = code.is_some_and(|code| code != 0);
                    noted = noted.max(Some(if failed {
                        Attention::Failed
                    } else {
                        Attention::Finished
                    }));
                }
            }
            if index != current
                && let Some(event) = noted
            {
                tab.note(event);
            }
        }
    }

    /// A program in tab `index` rang the bell. Flags the tab unless it
    /// is the one on screen.
    pub fn note_bell(&mut self, index: usize) {
        if index != self.current_tab
            && let Some(tab) = self.tabs.get_mut(index)
        {
            tab.note(Attention::Bell);
        }
    }
}

/// Split the leaf `target` inside `node`, directing the new pane down
/// the child that actually holds the target (so the move-only pane is
/// never lost).
///
/// An error if the way to the target ends at a page: a page has no
/// panes to split. The new pane is dropped then, and its shell with
/// it.
fn split_at(node: &mut PaneNode, target: PaneId, axis: SplitAxis, new_pane: Pane) -> Result<()> {
    match node {
        PaneNode::Leaf(pane) => {
            debug_assert_eq!(pane.id, target);
            node.split_this_leaf(axis, new_pane);
            Ok(())
        }
        PaneNode::Split { first, second, .. } => {
            if first.contains(target) {
                split_at(first, target, axis, new_pane)
            } else {
                split_at(second, target, axis, new_pane)
            }
        }
        // `split_focused` refuses a page tab before a shell is made
        // for it, so this is a bug if it is ever reached.
        PaneNode::Page(page) => {
            anyhow::bail!("asked to split the {page:?} page, which has no panes")
        }
    }
}

impl std::fmt::Debug for Pane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pane").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for NewPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewPane").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for MuxState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MuxState").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_terminal::pty::PtyEvent;
    use flux_types::ResolvedTheme;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU16, Ordering};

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

    struct FakeDomain {
        id: DomainId,
        spawned: Arc<AtomicU16>,
        /// Every spec it was asked to start, in order.
        specs: Arc<std::sync::Mutex<Vec<SpawnSpec>>>,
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

    /// A title set while a pane was unfocused is the tab's title once
    /// that pane is focused — it used to be dropped.
    #[test]
    fn a_tabs_title_is_its_focused_panes_title() {
        let mut mux = mux_with_tabs(1);
        mux.split_focused(SplitAxis::Horizontal, seed(0, 80, 24))
            .unwrap();
        let ids = mux.tabs[0].root.ids();
        let (first, second) = (ids[0], ids[1]);
        assert_eq!(mux.tabs[0].focus, second, "the new pane has focus");
        assert_eq!(mux.tabs[0].title(), None);

        // The unfocused pane sets a title; then the focused one does.
        mux.tabs[0].root.find_mut(first).unwrap().title = Some("build".into());
        assert_eq!(mux.tabs[0].title(), None);
        mux.tabs[0].root.find_mut(second).unwrap().title = Some("editor".into());
        assert_eq!(mux.tabs[0].title(), Some("editor"));

        mux.tabs[0].focus = first;
        assert_eq!(mux.tabs[0].title(), Some("build"));
    }

    #[test]
    fn activity_needs_all_three_to_call_a_program_waiting() {
        use std::time::Duration;
        let long = Some(QUIET_AFTER + Duration::from_millis(1));
        let short = Some(QUIET_AFTER.checked_sub(Duration::from_millis(1)).unwrap());
        // At a prompt nothing else matters.
        assert_eq!(activity(false, true, long), Activity::AtPrompt);
        // An agent or editor that has gone quiet: waiting.
        assert_eq!(activity(true, true, long), Activity::Waiting);
        assert_eq!(activity(true, true, Some(QUIET_AFTER)), Activity::Waiting);
        assert_eq!(activity(true, true, None), Activity::Waiting);
        // Still talking: working.
        assert_eq!(activity(true, true, short), Activity::Working);
        // A build that prints nothing for a minute is not waiting on
        // you — it never asked for keys.
        assert_eq!(activity(true, false, long), Activity::Working);
        assert_eq!(activity(true, false, None), Activity::Working);
    }

    #[test]
    fn the_sidebar_wakes_for_the_name_then_for_quiet_and_only_while_running() {
        use std::time::{Duration, Instant};
        let (mut pane, _) = recording_pane(false);
        let now = Instant::now();
        pane.note_output(now);
        assert_eq!(pane.next_sidebar_change(now), None, "at a prompt");

        pane.terminal.process_bytes(RUN);
        assert_eq!(pane.next_sidebar_change(now), Some(now + NAME_SETTLE));
        let named = now + NAME_SETTLE + Duration::from_millis(1);
        assert_eq!(pane.next_sidebar_change(named), Some(now + QUIET_AFTER));
        let later = now + QUIET_AFTER + Duration::from_millis(1);
        assert_eq!(pane.next_sidebar_change(later), None, "already quiet");

        // The fake PTY is not in raw mode, so this pane is working.
        assert_eq!(pane.activity(later), Activity::Working);
        pane.terminal.process_bytes(&done(0));
        assert_eq!(pane.activity(later), Activity::AtPrompt);

        let (mut fresh, _) = recording_pane(false);
        fresh.terminal.process_bytes(RUN);
        assert_eq!(fresh.next_sidebar_change(now), None, "never wrote");
    }

    /// The everyday case: sit at a prompt, type `sleep 100`, Enter.
    /// The shell's "command started" marker comes back as the answer
    /// to Enter — not activity, but it must still schedule the look-up
    /// that names the program.
    #[test]
    fn a_silent_command_started_with_enter_still_gets_its_name_looked_up() {
        use std::time::{Duration, Instant};
        let (mut pane, _) = recording_pane(false);
        let prompt = Instant::now();
        pane.note_output(prompt);

        // Ten seconds at the prompt, then Enter and the shell's answer.
        let enter = prompt + Duration::from_secs(10);
        pane.last_input = Some(enter);
        pane.terminal.process_bytes(RUN);
        let answer = enter + Duration::from_millis(20);
        pane.note_output(answer);

        assert_eq!(pane.last_output, Some(prompt), "the answer is not activity");
        assert_eq!(
            pane.next_sidebar_change(answer),
            Some(answer + NAME_SETTLE),
            "but the name look-up is scheduled"
        );
        let after = answer + NAME_SETTLE + Duration::from_millis(1);
        assert_eq!(pane.next_sidebar_change(after), None);
    }

    /// Typing into vim or an idle agent must not make it look busy:
    /// the echo of your own keys is not the program working.
    #[test]
    fn output_right_after_input_is_not_activity_for_a_quiet_program() {
        use std::time::{Duration, Instant};
        let (mut pane, written) = recording_pane(false);
        let start = Instant::now();
        pane.note_output(start);
        assert_eq!(pane.last_output, Some(start));

        // The program has been quiet a while; a key is typed.
        let typed = start + QUIET_AFTER + Duration::from_secs(1);
        pane.last_input = Some(typed);
        pane.note_output(typed + Duration::from_millis(5));
        assert_eq!(pane.last_output, Some(start), "the echo is ignored");
        assert_eq!(pane.last_byte, Some(typed + Duration::from_millis(5)));
        // Output that keeps coming after the window is real work.
        let working = typed + ECHO_WINDOW + Duration::from_millis(1);
        pane.note_output(working);
        assert_eq!(pane.last_output, Some(working));

        // `send` stamps input; the terminal's own replies do not.
        pane.last_input = None;
        assert!(pane.reply(b"\x1b[?1;2c"));
        assert_eq!(pane.last_input, None);
        assert!(pane.send(b"x"));
        assert!(pane.last_input.is_some());
        assert_eq!(sent(&written), "\x1b[?1;2cx");

        // A resize provokes a repaint: also an answer.
        pane.last_input = None;
        pane.resize_grid(90, 30);
        assert!(pane.last_input.is_some(), "resize stamps input");
    }

    /// Typing ahead at a program that is streaming must not hide its
    /// work: only a program that was quiet can be "just answering".
    #[test]
    fn typing_at_a_working_program_does_not_hide_its_work() {
        use std::time::{Duration, Instant};
        let (mut pane, _) = recording_pane(false);
        let start = Instant::now();
        pane.note_output(start);
        // Keys every 100ms while output streams every 100ms.
        let mut now = start;
        for _ in 0..40 {
            now += Duration::from_millis(100);
            pane.last_input = Some(now);
            pane.note_output(now + Duration::from_millis(10));
        }
        assert_eq!(pane.last_output, Some(now + Duration::from_millis(10)));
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

    fn recording_pane(fail: bool) -> (Pane, Arc<std::sync::Mutex<Vec<u8>>>) {
        let written = Arc::new(std::sync::Mutex::new(Vec::new()));
        let pane = Pane {
            id: 7,
            domain_id: 0,
            pty: Box::new(RecordingPty {
                written: written.clone(),
                fail,
            }),
            terminal: term(),
            input: InputEditor::new(),
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
            chrome: (false, 1),
            last_output: None,
            last_input: None,
            last_byte: None,
            title: None,
            command_title: None,
            said: None,
            said_by: None,
            start_dir: None,
        };
        (pane, written)
    }

    fn sent(written: &Arc<std::sync::Mutex<Vec<u8>>>) -> String {
        String::from_utf8(written.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn submit_sends_a_single_line_raw_and_accepts_it() {
        let (mut pane, written) = recording_pane(false);
        pane.terminal.process_bytes(b"\x1b[?2004h");
        assert!(pane.submit("ls -la"));
        assert_eq!(sent(&written), "ls -la\r");
    }

    #[test]
    fn submit_wraps_multi_line_input_only_when_the_shell_asked() {
        let (mut pane, written) = recording_pane(false);
        assert!(pane.submit("for x in 1 2\ndo echo $x\ndone"));
        assert_eq!(sent(&written), "for x in 1 2\ndo echo $x\ndone\r");

        let (mut pane, written) = recording_pane(false);
        pane.terminal.process_bytes(b"\x1b[?2004h");
        assert!(pane.submit("a\nb"));
        assert_eq!(sent(&written), "\x1b[200~a\nb\x1b[201~\r");
    }

    #[test]
    fn paste_wraps_by_the_terminal_mode() {
        let (mut pane, written) = recording_pane(false);
        assert!(pane.paste("one line"));
        assert_eq!(sent(&written), "one line");

        let (mut pane, written) = recording_pane(false);
        pane.terminal.process_bytes(b"\x1b[?2004h");
        assert!(pane.paste("one line"));
        assert_eq!(sent(&written), "\x1b[200~one line\x1b[201~");
    }

    #[test]
    fn a_dead_pty_reports_failure_instead_of_panicking() {
        let (mut pane, written) = recording_pane(true);
        assert!(!pane.send(b"x"));
        assert!(!pane.paste("x"));
        assert!(!pane.submit("x"));
        pane.resize_grid(100, 30);
        assert_eq!(pane.terminal.cols(), 100, "grid still resizes");
        assert!(written.lock().unwrap().is_empty());
    }

    fn term() -> TerminalState {
        TerminalState::new(80, 24, 100, ResolvedTheme::default())
    }

    fn wake() -> WakeCallback {
        Box::new(|| {})
    }

    /// The shell, in domain `domain_id`, at `cols` x `rows`.
    fn seed(domain_id: DomainId, cols: u16, rows: u16) -> NewPane {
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

    #[test]
    fn create_tab_spawns_through_the_domain_and_focuses_it() {
        let spawned = Arc::new(AtomicU16::new(0));
        let mut mux = MuxState::new();
        mux.add_domain(Box::new(FakeDomain {
            id: 7,
            spawned: spawned.clone(),
            specs: Arc::default(),
        }));
        assert!(mux.focused_pane().is_none(), "no tabs yet");

        mux.create_tab(seed(7, 80, 24)).unwrap();
        assert_eq!(spawned.load(Ordering::SeqCst), 1);
        assert_eq!(mux.tabs.len(), 1);
        assert_eq!(mux.current_tab, 0);

        let pane = mux.focused_pane_mut().unwrap();
        pane.pty.write(b"ls\r").unwrap();
        pane.terminal.process_bytes(b"output\r\n");

        // A second tab takes focus; ids stay distinct.
        mux.create_tab(seed(7, 80, 24)).unwrap();
        assert_eq!(mux.current_tab, 1);
        assert_ne!(mux.tabs[0].root.ids(), mux.tabs[1].root.ids());
        assert_ne!(mux.tabs[0].id, mux.tabs[1].id);
    }

    /// What the caller asks to run is what the domain is asked to
    /// start, for a new tab and for a split alike.
    #[test]
    fn the_spec_reaches_the_domain_unchanged() {
        let specs = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut mux = MuxState::new();
        mux.add_domain(Box::new(FakeDomain {
            id: 0,
            spawned: Arc::new(AtomicU16::new(0)),
            specs: specs.clone(),
        }));
        let in_tmp = SpawnSpec {
            command: Some(vec!["htop".into()]),
            cwd: Some("/tmp".into()),
            env: vec![("A".into(), "b".into())],
        };
        mux.create_tab(NewPane {
            spec: in_tmp.clone(),
            ..seed(0, 80, 24)
        })
        .unwrap();
        mux.split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
        assert_eq!(*specs.lock().unwrap(), [in_tmp, SpawnSpec::default()]);
    }

    fn mux_with_tabs(n: usize) -> MuxState {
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

    const RUN: &[u8] = b"\x1b]133;A\x1b\\\x1b]133;B\x1b\\\x1b]133;C\x1b\\";

    fn done(code: i32) -> Vec<u8> {
        format!("\x1b]133;D;{code}\x1b\\").into_bytes()
    }

    fn feed(mux: &mut MuxState, tab: usize, bytes: &[u8]) {
        let pane = mux.tabs[tab].focused_pane_mut().unwrap();
        pane.terminal.process_bytes(bytes);
        mux.track_activity();
    }

    #[test]
    fn a_command_finishing_in_a_background_tab_flags_it() {
        let mut mux = mux_with_tabs(3);
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        assert_eq!(mux.tabs[1].attention, None, "still running: no flag yet");
        feed(&mut mux, 1, &done(0));
        assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));

        feed(&mut mux, 2, RUN);
        feed(&mut mux, 2, &done(2));
        assert_eq!(mux.tabs[2].attention, Some(Attention::Failed));
        assert_eq!(mux.tabs[0].attention, None);
    }

    #[test]
    fn the_tab_on_screen_is_never_flagged() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 0, RUN);
        feed(&mut mux, 0, &done(1));
        mux.note_bell(0);
        assert_eq!(mux.tabs[0].attention, None);
    }

    #[test]
    fn showing_a_tab_clears_its_flag() {
        let mut mux = mux_with_tabs(3);
        mux.select_tab(0);
        for tab in [1, 2] {
            feed(&mut mux, tab, RUN);
            feed(&mut mux, tab, &done(1));
        }
        mux.select_tab(1);
        assert_eq!(mux.tabs[1].attention, None, "select");
        assert_eq!(mux.tabs[2].attention, Some(Attention::Failed), "untouched");
        mux.cycle_tab(1);
        assert_eq!(mux.tabs[2].attention, None, "cycle");

        // Closing the tab on screen shows its neighbour.
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &done(0));
        assert!(mux.tabs[1].attention.is_some());
        mux.close_tab(0);
        assert_eq!(mux.current_tab, 0);
        assert_eq!(mux.tabs[0].attention, None, "close");
    }

    #[test]
    fn the_more_important_flag_wins_whatever_the_order() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &done(3));
        mux.note_bell(1);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &done(0));
        assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));

        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &done(0));
        mux.note_bell(1);
        assert_eq!(mux.tabs[1].attention, Some(Attention::Bell));
        mux.note_bell(7); // no such tab: ignored
    }

    /// Typed ahead: the first command fails and the shell starts the
    /// next at once, all inside one batch of output. The failure must
    /// not be lost, and the later success must not paint over it.
    #[test]
    fn a_failure_followed_at_once_by_the_next_command_is_still_flagged() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 1, RUN);
        let mut batch = done(2);
        batch.extend_from_slice(RUN);
        feed(&mut mux, 1, &batch);
        assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));
        feed(&mut mux, 1, &done(0));
        assert_eq!(mux.tabs[1].attention, Some(Attention::Failed));

        // A whole command inside one batch is seen too.
        let mut whole = RUN.to_vec();
        whole.extend_from_slice(&done(0));
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        feed(&mut mux, 1, &whole);
        assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));
    }

    /// Commands that finished while a tab was on screen are spent:
    /// leaving the tab afterwards must not flag it for them.
    #[test]
    fn what_finished_on_screen_is_not_reported_after_leaving() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(1);
        feed(&mut mux, 1, RUN);
        feed(&mut mux, 1, &done(1));
        mux.select_tab(0);
        mux.track_activity();
        assert_eq!(mux.tabs[1].attention, None);
    }

    /// A command that was already running when the tab went to the
    /// background still flags it when it ends.
    #[test]
    fn a_command_started_on_screen_and_finished_off_screen_flags_the_tab() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(1);
        feed(&mut mux, 1, RUN);
        mux.select_tab(0);
        feed(&mut mux, 1, &done(0));
        assert_eq!(mux.tabs[1].attention, Some(Attention::Finished));
    }

    #[test]
    fn select_and_cycle_wrap_and_ignore_out_of_range() {
        let mut mux = mux_with_tabs(3);
        assert_eq!(mux.current_tab, 2, "newest tab focused");
        assert!(mux.select_tab(0));
        assert!(!mux.select_tab(0), "already focused");
        assert!(!mux.select_tab(9), "out of range is a no-op");
        assert_eq!(mux.current_tab, 0);
        assert!(mux.cycle_tab(-1));
        assert_eq!(mux.current_tab, 2, "wraps backward");
        assert!(mux.cycle_tab(1));
        assert_eq!(mux.current_tab, 0, "wraps forward");
        let mut single = mux_with_tabs(1);
        assert!(!single.cycle_tab(1), "single tab has nothing to cycle");
    }

    #[test]
    fn close_tab_keeps_focus_sensible() {
        let mut mux = mux_with_tabs(3);
        mux.select_tab(1);
        assert!(!mux.close_tab(0));
        assert_eq!(mux.current_tab, 0);
        assert_eq!(mux.tabs.len(), 2);
        mux.select_tab(1);
        assert!(!mux.close_tab(1));
        assert_eq!(mux.current_tab, 0);
        assert!(mux.close_tab(0));
        assert!(mux.focused_pane().is_none());
    }

    /// A page is a tab like any other in the list: it is opened at
    /// the end and comes to the front, opening it again goes back to
    /// the one there is, and the tab keys walk onto and past it.
    #[test]
    fn a_page_is_a_tab_in_the_list() {
        let mut mux = mux_with_tabs(2);
        mux.select_tab(0);
        mux.open_page(Page::Settings);
        assert_eq!((mux.tabs.len(), mux.current_tab), (3, 2));
        assert_eq!(mux.tabs[2].page(), Some(Page::Settings));
        assert_eq!(mux.tabs[0].page(), None);
        mux.select_tab(0);
        mux.open_page(Page::Settings);
        assert_eq!(
            (mux.tabs.len(), mux.current_tab),
            (3, 2),
            "not a second one"
        );
        assert!(mux.cycle_tab(1));
        assert_eq!(mux.current_tab, 0);
        assert!(mux.cycle_tab(-1));
        assert_eq!(mux.current_tab, 2);
    }

    /// Leaving a page goes back to the shell it was opened from, not
    /// to whichever shell stands before it in the list; and a shell
    /// tab closing never brings a page to the front uninvited.
    #[test]
    fn a_page_remembers_the_shell_behind_it() {
        let mut mux = mux_with_tabs(3);
        mux.select_tab(0);
        mux.open_page(Page::Settings);
        assert_eq!(mux.shell_behind(), Some(0), "opened from the first tab");
        assert_eq!(mux.front_shell_tab(), Some(0));
        // Looked at again from the page itself: the answer holds.
        mux.open_page(Page::Settings);
        assert_eq!(mux.shell_behind(), Some(0));
        // The shell it was opened from closes: the nearest before.
        mux.close_tab(0);
        assert_eq!(mux.tabs.len(), 3);
        assert_eq!(mux.tabs[mux.current_tab].page(), Some(Page::Settings));
        assert_eq!(mux.shell_behind(), Some(1));

        // [A, B, Settings], B in front, B closes: A, not Settings.
        let mut mux = mux_with_tabs(2);
        mux.open_page(Page::Settings);
        mux.select_tab(1);
        assert!(!mux.close_tab(1));
        assert_eq!(mux.current_tab, 0);
        assert_eq!(mux.tabs[0].page(), None);

        // [A, Settings, C], C in front, C closes: A.
        let mut mux = mux_with_tabs(1);
        mux.open_page(Page::Settings);
        mux.create_tab(seed(0, 80, 24)).unwrap();
        assert_eq!(mux.current_tab, 2);
        assert!(!mux.close_tab(2));
        assert_eq!(mux.current_tab, 0);

        // The page itself closing goes back where it was opened from.
        let mut mux = mux_with_tabs(3);
        mux.select_tab(1);
        mux.open_page(Page::Settings);
        assert!(!mux.close_tab(3));
        assert_eq!(mux.current_tab, 1);
    }

    /// A page has no panes: nothing to focus, lay out, split or zoom,
    /// and "close the focused pane" means close its tab.
    #[test]
    fn a_page_has_no_panes() {
        let mut mux = mux_with_tabs(1);
        mux.open_page(Page::Settings);
        assert!(mux.focused_pane().is_none());
        let tab = mux.focused_tab_mut().unwrap();
        tab.layout(Rect::new(0.0, 0.0, 800.0, 600.0));
        assert!(tab.visible_panes().is_empty() && tab.dividers().is_empty());
        assert!(!tab.toggle_zoom(), "nothing to zoom");
        assert!(!tab.focus_direction(1, 0));
        let error = mux
            .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("no pane to split"),
            "{error:#}"
        );
        assert_eq!(
            mux.tabs[0].root.panes().len(),
            1,
            "no shell was started for it"
        );
        assert!(mux.close_focused_pane(), "the caller closes the tab");
    }

    /// The window's work is done when no shell is left, whether or
    /// not a page is still open.
    #[test]
    fn closing_the_last_shell_leaves_nothing_to_do() {
        let mut mux = mux_with_tabs(2);
        mux.open_page(Page::Settings);
        assert!(!mux.no_shells_left());
        assert!(!mux.close_tab(0), "one shell left");
        assert!(mux.close_tab(0), "only the page is left");
        assert!(mux.no_shells_left());
        // Closing a page is never the end while a shell remains.
        let mut mux = mux_with_tabs(1);
        mux.open_page(Page::Settings);
        assert!(!mux.close_tab(1));
        assert_eq!(mux.current_tab, 0);
    }

    #[test]
    fn create_tab_with_unknown_domain_errors() {
        let mut mux = MuxState::new();
        let result = mux.create_tab(seed(99, 80, 24));
        let err = result.expect_err("unknown domain must error");
        assert!(err.to_string().contains("no domain"), "{err}");
    }

    // ---- splits ----

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the sizes are chosen so the split comes out exact; a pane off by any amount is the bug"
    )]
    fn split_lays_out_side_by_side_and_focuses_the_new_pane() {
        let mut mux = mux_with_tabs(1);
        let first = mux.focused_pane().unwrap().id;
        let new = mux
            .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
        assert_ne!(new, first);
        assert_eq!(mux.focused_pane().unwrap().id, new, "new pane takes focus");

        let tab = mux.focused_tab_mut().unwrap();
        tab.root
            .layout(Rect::new(0.0, 0.0, 200.0 + SPLIT_GUTTER, 100.0));
        let a = tab.root.find(first).unwrap().viewport;
        let b = tab.root.find(new).unwrap().viewport;
        assert_eq!(a.x, 0.0);
        assert_eq!(a.width, 100.0);
        assert_eq!(b.x, 100.0 + SPLIT_GUTTER, "the gutter between");
        assert_eq!(b.width, 100.0);
        assert_eq!(a.height, 100.0);
        let mut dividers = Vec::new();
        tab.root.dividers(
            Rect::new(0.0, 0.0, 200.0 + SPLIT_GUTTER, 100.0),
            &mut dividers,
        );
        assert_eq!(dividers.len(), 1);
        assert_eq!(dividers[0].x, 100.0);
        assert_eq!(dividers[0].width, SPLIT_GUTTER);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the sizes are chosen so the split comes out exact; a pane off by any amount is the bug"
    )]
    fn nested_split_and_directional_focus() {
        let mut mux = mux_with_tabs(1);
        let a = mux.focused_pane().unwrap().id;
        let b = mux
            .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
        // Split the right pane vertically: c below b.
        let c = mux
            .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
            .unwrap();
        let tab = mux.focused_tab_mut().unwrap();
        tab.root.layout(Rect::new(
            0.0,
            0.0,
            200.0 + SPLIT_GUTTER,
            100.0 + SPLIT_GUTTER,
        ));
        assert_eq!(tab.root.ids(), vec![a, b, c]);
        let vb = tab.root.find(b).unwrap().viewport;
        let vc = tab.root.find(c).unwrap().viewport;
        assert_eq!(vb.y, 0.0);
        assert_eq!(vc.y, 50.0 + SPLIT_GUTTER);
        assert_eq!(vb.height, 50.0);

        // From c (bottom-right): up → b, left → a.
        assert_eq!(tab.focus, c);
        assert!(tab.focus_direction(0, -1));
        assert_eq!(tab.focus, b);
        assert!(tab.focus_direction(-1, 0));
        assert_eq!(tab.focus, a);
        assert!(!tab.focus_direction(-1, 0), "nothing left of a");
        assert!(tab.focus_direction(1, 0));
        assert!(tab.focus == b || tab.focus == c);
    }

    /// One tab, two panes side by side over an 800x600 content rect;
    /// returns (mux, left id, right id). Focus is on the right pane.
    fn split_tab() -> (MuxState, PaneId, PaneId) {
        let mut mux = mux_with_tabs(1);
        let left = mux.focused_pane().unwrap().id;
        let right = mux
            .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
        mux.tabs[0].layout(split_tab_content());
        (mux, left, right)
    }

    fn visible_ids(tab: &Tab) -> Vec<PaneId> {
        tab.visible_panes().iter().map(|p| p.id).collect()
    }

    #[test]
    fn zoom_gives_the_focused_pane_the_whole_tab_and_back() {
        let (mut mux, left, right) = split_tab();
        let tab = &mut mux.tabs[0];
        let left_before = tab.root.find(left).unwrap().viewport;
        let right_before = tab.root.find(right).unwrap().viewport;
        assert_eq!(tab.dividers().len(), 1);

        zooming_shows_the_focused_pane_alone(tab, (left, left_before), right);
        a_layout_while_zoomed_resizes_only_the_zoomed_pane(tab, (left, left_before), right);
        zooming_again_puts_both_panes_back(tab, left, (right, right_before));
    }

    /// The content rect `split_tab` lays its tab out over.
    fn split_tab_content() -> Rect {
        Rect::new(0.0, 0.0, 800.0, 600.0)
    }

    /// `left` is the hidden pane and where it was before the zoom.
    fn zooming_shows_the_focused_pane_alone(tab: &mut Tab, left: (PaneId, Rect), right: PaneId) {
        let (left, left_before) = left;
        assert!(tab.toggle_zoom());
        assert!(tab.is_zoomed());
        assert_eq!(visible_ids(tab), vec![right]);
        assert_eq!(tab.hidden_panes(), 1);
        assert_eq!(tab.root.find(right).unwrap().viewport, split_tab_content());
        assert_eq!(
            tab.root.find(left).unwrap().viewport,
            left_before,
            "the hidden pane keeps its place"
        );
        assert!(tab.dividers().is_empty(), "no divider to draw");
    }

    /// A layout over a new rect while zoomed resizes only the zoomed
    /// pane. The tab is laid out over its first rect again after.
    fn a_layout_while_zoomed_resizes_only_the_zoomed_pane(
        tab: &mut Tab,
        left: (PaneId, Rect),
        right: PaneId,
    ) {
        let (left, left_before) = left;
        let bigger = Rect::new(0.0, 0.0, 1000.0, 700.0);
        tab.layout(bigger);
        assert_eq!(tab.root.find(right).unwrap().viewport, bigger);
        assert_eq!(tab.root.find(left).unwrap().viewport, left_before);
        tab.layout(split_tab_content());
    }

    /// `right` is the zoomed pane and where it was before the zoom.
    fn zooming_again_puts_both_panes_back(tab: &mut Tab, left: PaneId, right: (PaneId, Rect)) {
        let (right, right_before) = right;
        assert!(tab.toggle_zoom());
        assert!(!tab.is_zoomed());
        assert_eq!(visible_ids(tab), vec![left, right]);
        assert_eq!(tab.hidden_panes(), 0);
        assert_eq!(tab.root.find(right).unwrap().viewport, right_before);
        assert_eq!(tab.dividers().len(), 1);
    }

    #[test]
    fn a_lone_pane_cannot_be_zoomed() {
        let mut mux = mux_with_tabs(1);
        assert!(!mux.tabs[0].toggle_zoom());
        assert!(!mux.tabs[0].is_zoomed());
    }

    #[test]
    fn focus_moves_out_of_zoom_among_the_restored_panes() {
        let (mut mux, left, right) = split_tab();
        let tab = &mut mux.tabs[0];
        tab.toggle_zoom();
        // Toward the edge: nowhere to go, but zoom still ends.
        assert!(!tab.focus_direction(1, 0));
        assert!(!tab.is_zoomed());
        assert_eq!(tab.focus, right);

        tab.toggle_zoom();
        assert!(tab.focus_direction(-1, 0));
        assert!(!tab.is_zoomed());
        assert_eq!(tab.focus, left);
    }

    #[test]
    fn splitting_and_closing_end_zoom() {
        let (mut mux, _, _) = split_tab();
        mux.tabs[0].toggle_zoom();
        mux.split_focused(SplitAxis::Vertical, seed(0, 40, 12))
            .unwrap();
        assert!(!mux.tabs[0].is_zoomed());
        assert_eq!(mux.tabs[0].visible_panes().len(), 3);

        mux.tabs[0].toggle_zoom();
        assert!(!mux.close_focused_pane());
        assert!(!mux.tabs[0].is_zoomed());
        assert_eq!(mux.tabs[0].visible_panes().len(), 2);
    }

    #[test]
    fn zoom_survives_a_hidden_shell_exiting_unless_it_was_the_last() {
        let (mut mux, left, right) = split_tab();
        let third = mux
            .split_focused(SplitAxis::Vertical, seed(0, 40, 12))
            .unwrap();
        mux.tabs[0].toggle_zoom();
        assert_eq!(mux.tabs[0].hidden_panes(), 2);

        assert_eq!(mux.remove_pane_anywhere(left), None);
        assert!(mux.tabs[0].is_zoomed());
        assert_eq!(mux.tabs[0].hidden_panes(), 1);
        assert_eq!(visible_ids(&mux.tabs[0]), vec![third]);

        assert_eq!(mux.remove_pane_anywhere(right), None);
        assert!(!mux.tabs[0].is_zoomed(), "nothing left to hide");
        assert_eq!(visible_ids(&mux.tabs[0]), vec![third]);
    }

    #[test]
    fn the_zoomed_shell_exiting_brings_the_others_back() {
        let (mut mux, left, right) = split_tab();
        mux.tabs[0].toggle_zoom();
        assert_eq!(mux.remove_pane_anywhere(right), None);
        let tab = &mux.tabs[0];
        assert!(!tab.is_zoomed());
        assert_eq!(tab.focus, left);
        assert_eq!(visible_ids(tab), vec![left]);
    }

    #[test]
    fn close_pane_collapses_the_split_and_refocuses() {
        let mut mux = mux_with_tabs(1);
        let a = mux.focused_pane().unwrap().id;
        let b = mux
            .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
            .unwrap();
        assert_eq!(mux.focused_pane().unwrap().id, b);
        assert!(!mux.close_focused_pane(), "tab still has a pane");
        assert_eq!(mux.focused_pane().unwrap().id, a);
        assert!(matches!(mux.focused_tab().unwrap().root, PaneNode::Leaf(_)));
        assert!(mux.close_focused_pane(), "last pane → tab is empty");
    }

    #[test]
    fn exited_pane_is_removed_from_its_tab() {
        let mut mux = mux_with_tabs(2);
        // Split tab 1 (current), then go to tab 0.
        let b = mux
            .split_focused(SplitAxis::Vertical, seed(0, 80, 12))
            .unwrap();
        mux.select_tab(0);
        assert_eq!(mux.remove_pane_anywhere(b), None, "tab 1 still has a pane");
        assert!(matches!(mux.tabs[1].root, PaneNode::Leaf(_)));
        let lone = mux.tabs[0].root.ids()[0];
        assert_eq!(
            mux.remove_pane_anywhere(lone),
            Some(0),
            "root leaf → tab empty"
        );
    }
}

#[cfg(test)]
mod seam {
    /// The reason this crate exists: the model must not reach for the
    /// window or the GPU. A dependency added here by mistake fails
    /// this test, with the reason, before it fails a design.
    #[test]
    fn the_model_names_no_window_or_gpu_package() {
        let manifest = include_str!("../Cargo.toml");
        let deps = manifest
            .split("[dependencies]")
            .nth(1)
            .expect("the manifest has a [dependencies] table");
        for banned in ["winit", "wgpu", "flux-renderer", "flux-app", "arboard"] {
            assert!(
                !deps.contains(banned),
                "flux-mux must not depend on {banned}: it is the model, not the view"
            );
        }
    }
}
