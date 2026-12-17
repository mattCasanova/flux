//! One pane: a shell, its terminal and input editor, and what goes to
//! its program. What can be told of the program from outside
//! (working, waiting, at a prompt) is in `activity.rs`.

mod activity;

pub use activity::{Activity, ECHO_WINDOW, NAME_SETTLE, QUIET_AFTER, activity};

use flux_input::InputEditor;
use flux_terminal::pty::{PtyEvent, WakeCallback};
use flux_terminal::state::TerminalState;
use flux_terminal::{DomainId, PaneId, Pty, SpawnSpec};
use flux_types::Rect;
use flux_types::num;

/// A single shell instance: its PTY connection and terminal state.
pub struct Pane {
    /// The pane's id, unlike any other pane's in the session.
    pub id: PaneId,
    /// Which domain runs this pane; read once there is more than one.
    pub domain_id: DomainId,
    /// The connection to the pane's shell: writes go to it, its output
    /// is read from it. Not reachable from outside the crate: bytes
    /// go to the shell through `send` and `reply` only.
    pub(crate) pty: Box<dyn Pty + Send>,
    /// The pane's screen and scrollback, built from what the shell prints.
    pub terminal: TerminalState,
    /// This pane's own input editor — every pane is a full mini
    /// terminal with its own bar (per-split input, dogfood 08-15).
    pub input: InputEditor,
    /// Pixel rectangle this pane paints into (grid + its input bar).
    pub viewport: Rect,
    /// How far below the viewport's top the grid starts, in pixels:
    /// what its rows and the input bar leave over, put above them so
    /// the output runs down to the bar. Set at layout.
    pub grid_inset: f32,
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
    /// The pane's shell marks no prompt (Flux has no integration for
    /// it): the pane is a plain terminal. Nothing says when the
    /// shell is at a prompt, so the pane has no input box and every
    /// key goes to the shell. Set when the pane is started, from its
    /// domain.
    pub plain: bool,
    /// How often this pane's programs were refused the clipboard.
    pub clipboard_refused: ClipboardRefusals,
    /// This pane's writes to the clipboard, held to one in a window
    /// of time.
    pub clipboard_writes: crate::ClipboardWrites,
}

/// How often a pane's programs were refused the clipboard (OSC 52),
/// by the reason.
///
/// Kept so that the log says the first refusal of a kind and then
/// every thousandth, not each one: a program can ask ten thousand
/// times a second.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardRefusals {
    /// It asked to read the clipboard.
    pub reads: u64,
    /// It asked to write, and writes are switched off.
    pub writes_off: u64,
    /// It asked to write more than Flux takes.
    pub too_long: u64,
    /// It asked to write, in a way that could not be read.
    pub unreadable: u64,
}

/// A title set this soon after a command starts is taken for the
/// shell's own (its "now running: …" title), not the program's.
pub const TITLE_SETTLE: std::time::Duration = std::time::Duration::from_millis(60);

/// What a bracketed paste starts and ends with.
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// `text` with no end-of-paste marker in it. Taking one out can
/// bring the two halves of another together (`ESC[20` + `1~`), so
/// it is done until none is left.
fn without_paste_end(text: &str) -> std::borrow::Cow<'_, str> {
    let mut text = std::borrow::Cow::Borrowed(text);
    while text.contains(PASTE_END) {
        text = std::borrow::Cow::Owned(text.replace(PASTE_END, ""));
    }
    text
}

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

impl Pane {
    /// A pane whose shell, on the other end of `pty`, has said and
    /// been sent nothing yet. It has no place on the screen and no
    /// folder to start in until its maker gives it one.
    pub(crate) fn new(
        id: PaneId,
        domain_id: DomainId,
        pty: Box<dyn Pty + Send>,
        terminal: TerminalState,
        input: InputEditor,
    ) -> Self {
        Self {
            id,
            domain_id,
            pty,
            terminal,
            input,
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
            grid_inset: 0.0,
            chrome: (false, 1),
            last_output: None,
            last_input: None,
            last_byte: None,
            title: None,
            command_title: None,
            said: None,
            said_by: None,
            start_dir: None,
            plain: false,
            clipboard_refused: ClipboardRefusals::default(),
            clipboard_writes: crate::ClipboardWrites::default(),
        }
    }

    /// True when what is typed goes to the pane's program and not to
    /// its input box: a full-screen program has the pane, a command
    /// is running (it may ask for a password, or read keys one at a
    /// time), or the shell is a plain one.
    #[must_use]
    pub fn program_has_keys(&self) -> bool {
        self.plain || self.terminal.is_alt_screen() || self.terminal.is_executing()
    }

    /// True when the pane has no input box at all: a full-screen
    /// program has it, or its shell is a plain one.
    #[must_use]
    pub fn boxless(&self) -> bool {
        self.plain || self.terminal.is_alt_screen()
    }

    /// The folder this pane's shell is in: what the shell last
    /// reported, or, until it reports, where it was asked to start.
    #[must_use]
    pub fn folder(&self) -> Option<&std::path::Path> {
        self.terminal.cwd().or(self.start_dir.as_deref())
    }
}

impl Pane {
    /// Send bytes of the user's input to the program at `now`: keys,
    /// a mouse report. Returns false when the write failed.
    ///
    /// The shell's own line may hold them now, so the command the
    /// shell next runs is not known to be any line the box sends
    /// ([`TerminalState::keys_sent`] says which). Every door for the
    /// user's input but [`Pane::submit`] says so, here, so no caller
    /// can leave it out.
    ///
    /// A failed write means the PTY is gone or wedged — the keystroke
    /// is lost either way, so it is logged (with the pane and size, not
    /// the bytes: they may be a password) rather than dropped in
    /// silence. The pane itself is closed by the PTY's `Exited` event.
    ///
    /// [`TerminalState::keys_sent`]: flux_terminal::state::TerminalState::keys_sent
    pub fn send(&mut self, bytes: &[u8], now: std::time::Instant) -> bool {
        self.terminal.keys_sent(bytes);
        self.write_input(bytes, now)
    }

    /// Send the shell a line of Flux's own (the integration script's
    /// `source`), not the user's input: no block loses its line for
    /// it.
    pub fn send_setup(&mut self, bytes: &[u8], now: std::time::Instant) -> bool {
        self.write_input(bytes, now)
    }

    /// Write input at `now`, saying nothing of what the shell's next
    /// command is: the doors above say that.
    fn write_input(&mut self, bytes: &[u8], now: std::time::Instant) -> bool {
        self.last_input = Some(now);
        self.reply(bytes)
    }

    /// What the shell has sent since the last call. Does not wait.
    #[must_use]
    pub fn read_events(&self) -> Vec<PtyEvent> {
        self.pty.read_events()
    }

    /// The name of the program in front in the pane's shell, if the
    /// system can tell.
    #[must_use]
    pub fn foreground_process_name(&self) -> Option<String> {
        self.pty.foreground_process_name()
    }

    /// Write bytes that are not the user's doing — the terminal's own
    /// answers to a program's queries. Same as [`Pane::send`], but
    /// does not count as input, and leaves a line waiting for the
    /// shell's next command as it was: the program that asked reads
    /// the answer.
    ///
    /// Every write goes through here. One that fails, whole or part
    /// way, leaves what reached the shell's line unknown, whatever its
    /// door said of it before the write
    /// ([`TerminalState::write_failed`]).
    ///
    /// [`TerminalState::write_failed`]: flux_terminal::state::TerminalState::write_failed
    pub fn reply(&mut self, bytes: &[u8]) -> bool {
        match self.pty.write(bytes) {
            Ok(()) => true,
            Err(e) => {
                log::warn!(
                    "pane {}: PTY write of {} bytes failed: {e:#}",
                    self.id,
                    bytes.len()
                );
                self.terminal.write_failed();
                false
            }
        }
    }

    /// Send text as one paste: wrapped in bracketed-paste markers when
    /// the program on the other end asked for them, raw otherwise.
    ///
    /// Wrapped text has every end-of-paste marker taken out of it
    /// first. Left in, one would end the paste early, and the rest
    /// of the text would reach the program as keys typed: a line
    /// ending in a return would be run. What is pasted is not always
    /// the user's own words: a web page can put text on the
    /// clipboard, and so can a program in a pane (OSC 52).
    ///
    /// It is the user's input, as [`Pane::send`] is: on the main
    /// screen the block of the shell's next command keeps no line.
    pub fn paste(&mut self, text: &str, now: std::time::Instant) -> bool {
        self.terminal.paste_sent();
        self.write_paste(text, now)
    }

    /// [`Pane::paste`], saying nothing of what the shell's next
    /// command is.
    fn write_paste(&mut self, text: &str, now: std::time::Instant) -> bool {
        if !self.terminal.is_bracketed_paste() {
            return self.write_input(text.as_bytes(), now);
        }
        self.write_input(PASTE_START.as_bytes(), now)
            && self.write_input(without_paste_end(text).as_bytes(), now)
            && self.write_input(PASTE_END.as_bytes(), now)
    }

    /// Submit a command line from the input editor and accept it.
    ///
    /// Multi-line buffers must reach the shell as ONE unit. Raw
    /// embedded `\n` is one accept-line per line in zle, which
    /// shatters loops into per-line parse errors. Bracketed paste
    /// loads the whole block into the shell's edit buffer; the
    /// trailing `\r` then accepts it in a single parse.
    ///
    /// Once the shell has had all of it, as one line, the terminal
    /// keeps the line for the block it starts. Several lines sent raw
    /// (the shell did not ask for pastes bracketed) run one by one,
    /// and a paste whose end marker was taken out of it is not the
    /// line sent; a single line with a control character in it is not
    /// the line the shell runs (a Tab asks it to complete, an Esc
    /// starts a key); and a submit with a failed write may have left
    /// part of itself on the shell's line: then no block keeps a line
    /// until the next submit.
    pub fn submit(&mut self, line: &str, now: std::time::Instant) -> bool {
        let several = line.contains('\n');
        let whole = if several {
            self.terminal.is_bracketed_paste() && without_paste_end(line) == line
        } else {
            !line.chars().any(char::is_control)
        };
        let sent = if several {
            self.write_paste(line, now)
        } else {
            self.write_input(line.as_bytes(), now)
        };
        let accepted = sent && self.write_input(b"\r", now);
        if accepted && whole {
            self.terminal.submitted(line);
        } else {
            self.terminal.submitted_in_parts();
        }
        accepted
    }

    /// Resize the terminal grid, at `now`, and tell the shell. A
    /// failed PTY resize leaves the program drawing for the old size
    /// — logged.
    pub fn resize_grid(&mut self, cols: usize, rows: usize, now: std::time::Instant) {
        // The repaint a resize provokes is an answer, not work.
        self.last_input = Some(now);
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
