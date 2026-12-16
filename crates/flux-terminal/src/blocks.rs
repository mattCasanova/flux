//! Side-channel OSC interceptor that runs in parallel with alacritty's
//! `ansi::Processor`.
//!
//! # Why a side parser
//!
//! We need to see OSC 7 (cwd) and OSC 133 (prompt / command / exit code)
//! sequences so Flux can implement shell integration and command blocks.
//! The obvious approach — "wrap `Term<EventProxy>` as a `vte::Perform` and
//! forward everything" — does not work, for three compounding reasons:
//!
//! 1. `vte::ansi::Processor::advance<H>` requires `H: Handler`, not
//!    `H: Perform`. The trait shape is wrong for a wrapper.
//! 2. `Term` implements `Handler`, not `Perform` — there's no user-facing
//!    `Term::osc_dispatch` to forward to. A transparent wrapper would need
//!    to re-implement all ~80 `Handler` methods.
//! 3. Even with the right trait, the `Performer` inside `vte::ansi` only
//!    dispatches a short whitelist of OSCs (0/2/4/8/10/11/12/22/50/52/
//!    104/110/111/112). OSC 7 and OSC 133 fall through to `unhandled` and
//!    are dropped before they ever reach the `Handler`.
//!
//! The fix is to run two parsers. Alacritty's main `ansi::Processor`
//! stays exactly as it is today — driving `Term`, updating the grid. In
//! parallel, we feed the same PTY byte stream into a stock `vte::Parser`
//! driving this `BlockCapture` impl. Because `vte::Parser` is the raw
//! parser-level interface that fires *before* alacritty's ansi filtering,
//! OSC 7 / OSC 133 arrive verbatim in our `osc_dispatch`.
//!
//! # Cost
//!
//! `vte::Parser::advance` is a tight per-byte state machine. For typical
//! PTY throughput (a few MB/s peak during `cat` of a large file) the side
//! parser adds sub-microsecond overhead per KB — negligible next to
//! alacritty's grid updates or the renderer's per-frame work.

use std::path::{Path, PathBuf};

use alacritty_terminal::vte::Perform;
use percent_encoding::percent_decode_str;

/// Current phase of the prompt/command lifecycle tracked by OSC 133.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShellPhase {
    /// Prompt is being displayed, waiting for user input.
    Prompt,
    /// User is typing a command (between prompt end and Enter).
    Input,
    /// Command is executing.
    Executing,
    /// Idle — no shell integration or before first prompt.
    #[default]
    Idle,
}

/// Something the side parser saw that the row tracker must act on
/// *at the byte where it happened* — see `TerminalState::process_bytes`
/// for how the feed is split so the main parser is caught up first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamEvent {
    /// OSC 133;A — prompt start.
    PromptStart,
    /// OSC 133;B — prompt end, user input begins.
    PromptEnd,
    /// OSC 133;C — command execution start.
    OutputStart,
    /// `OSC 133;D[;code]` — command finished.
    CommandEnd(Option<i32>),
    /// `CSI 2 J` — whole screen cleared (`clear`, zle's clear-screen).
    ScreenCleared,
    /// `CSI 3 J` — scrollback history wiped (macOS `clear` sends it).
    HistoryCleared,
    /// RIS (`ESC c`) — full terminal reset, screen and history gone.
    Reset,
    /// `CSI > flags u` — the program put a keyboard mode on its
    /// stack (Kitty keyboard protocol); `CSI < n u` — it took `n` off.
    KeyboardPushed,
    KeyboardPopped(u16),
    /// OSC 7501 `?` — the program asks whether Flux listens for its
    /// status. An event, so that the answer goes out where the
    /// question stood among the other things it asked.
    StatusAsked,
}

/// The most names taken from one report, and the longest: a shell
/// has a few thousand; anything can print the sequence.
const NAMES_MOST: usize = 50_000;
const NAME_MOST: usize = 128;

/// Side-channel OSC interceptor. See module docs for the design rationale.
#[derive(Default)]
pub(crate) struct BlockCapture {
    /// The shell's current working directory, updated on each OSC 7.
    cwd: Option<PathBuf>,
    /// Current shell lifecycle phase from OSC 133.
    phase: Option<ShellPhase>,
    /// Exit code of the last finished command from OSC 133;D.
    last_exit_code: Option<i32>,
    /// Events fired since the last `take_events` — drained by the
    /// terminal after every feed run.
    events: Vec<StreamEvent>,
    /// Every name the shell says it can run (commands, builtins,
    /// aliases, functions), as its integration last reported them.
    names: Option<std::sync::Arc<std::collections::HashSet<String>>>,
    /// The names changed since the last `take_names_changed`.
    names_changed: bool,
    /// What the program says it is doing (OSC 7501), and whether it
    /// has asked if Flux listens and not yet been answered.
    status: crate::status::Records,
    /// The records changed since the last `take_status_changed`.
    status_changed: bool,
    /// What programs asked of the clipboard (OSC 52), not yet taken.
    clipboard_asks: Vec<crate::clipboard::ClipboardAsk>,
}

impl BlockCapture {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }

    pub(crate) fn shell_phase(&self) -> ShellPhase {
        self.phase.unwrap_or(ShellPhase::Idle)
    }

    /// True once any OSC 133 marker has been seen — i.e. shell
    /// integration is live on this PTY. Gates the phase-based keyboard
    /// routing so sessions without integration keep classic behavior.
    pub(crate) const fn integration_active(&self) -> bool {
        self.phase.is_some()
    }

    pub(crate) const fn last_exit_code(&self) -> Option<i32> {
        self.last_exit_code
    }

    pub(crate) const fn names(&self) -> Option<&std::sync::Arc<std::collections::HashSet<String>>> {
        self.names.as_ref()
    }

    /// OSC 7770 `names;a b c`: Flux's own message from its shell
    /// integration, listing what the shell can run. Each report
    /// replaces the last.
    fn handle_osc_7770(&mut self, params: &[&[u8]]) {
        let [_, b"names", list] = params else { return };
        let Ok(list) = std::str::from_utf8(list) else {
            return;
        };
        let names: std::collections::HashSet<String> = list
            .split(' ')
            .filter(|name| !name.is_empty() && name.len() <= NAME_MOST)
            .take(NAMES_MOST)
            .map(str::to_string)
            .collect();
        // A shell can always run something. An empty list is not the
        // shell's word, and taken as such it would make every command
        // look missing.
        if names.is_empty() {
            return;
        }
        self.names = Some(std::sync::Arc::new(names));
        self.names_changed = true;
    }

    /// True once after the shell's names change.
    pub(crate) fn take_names_changed(&mut self) -> bool {
        std::mem::take(&mut self.names_changed)
    }

    pub(crate) const fn status(&self) -> &crate::status::Records {
        &self.status
    }

    /// True once if the program's records have changed.
    pub(crate) fn take_status_changed(&mut self) -> bool {
        std::mem::take(&mut self.status_changed)
    }

    /// OSC 7501: a question or a report from the program. A body
    /// with a `;` in it is not one the protocol allows.
    fn handle_osc_7501(&mut self, params: &[&[u8]]) {
        let [_, body] = params else { return };
        match self.status.hear(body) {
            crate::status::Heard::Question => self.events.push(StreamEvent::StatusAsked),
            crate::status::Heard::Report => self.status_changed = true,
            crate::status::Heard::Nothing => {}
        }
    }

    /// The program's word no longer stands: its command has ended, a
    /// new one has begun, the shell is at a new prompt, the terminal
    /// was reset, or the program that spoke is seen to be gone.
    pub(crate) fn forget_status(&mut self) {
        if self.status.forget() {
            self.status_changed = true;
        }
    }

    /// What programs asked of the clipboard since the last call.
    pub(crate) fn take_clipboard_asks(&mut self) -> Vec<crate::clipboard::ClipboardAsk> {
        std::mem::take(&mut self.clipboard_asks)
    }

    /// Drain the events fired since the last call.
    pub(crate) fn take_events(&mut self) -> Vec<StreamEvent> {
        std::mem::take(&mut self.events)
    }

    /// True if any event fired since the last `take_events`.
    pub(crate) const fn has_events(&self) -> bool {
        !self.events.is_empty()
    }

    /// Parse OSC 7: `\x1b]7;file://hostname/path\x07`
    fn handle_osc_7(&mut self, params: &[&[u8]]) {
        let Some(url) = params.get(1).and_then(|b| std::str::from_utf8(b).ok()) else {
            return;
        };
        let Some(rest) = url.strip_prefix("file://") else {
            return;
        };
        let Some(encoded) = rest.find('/').and_then(|path_start| rest.get(path_start..)) else {
            return;
        };
        let decoded = percent_decode_str(encoded).decode_utf8_lossy();
        self.cwd = Some(PathBuf::from(decoded.into_owned()));
    }

    /// Parse OSC 133: shell integration lifecycle events.
    ///
    /// - `133;A` — prompt start
    /// - `133;B` — command start (user typing)
    /// - `133;C` — execution start
    /// - `133;D[;exit_code]` — command finished
    fn handle_osc_133(&mut self, params: &[&[u8]]) {
        let Some(sub) = params.get(1).and_then(|b| std::str::from_utf8(b).ok()) else {
            return;
        };
        match sub {
            "A" => {
                self.forget_status();
                self.phase = Some(ShellPhase::Prompt);
                self.events.push(StreamEvent::PromptStart);
                log::debug!("OSC 133;A — prompt start");
            }
            "B" => {
                self.phase = Some(ShellPhase::Input);
                self.events.push(StreamEvent::PromptEnd);
                log::debug!("OSC 133;B — command start");
            }
            "C" => {
                // Whatever was said at the prompt (a background job,
                // a straggler) is not this command's word.
                self.forget_status();
                self.phase = Some(ShellPhase::Executing);
                self.events.push(StreamEvent::OutputStart);
                log::debug!("OSC 133;C — execution start");
            }
            _ if sub.starts_with('D') => {
                self.forget_status();
                self.phase = Some(ShellPhase::Idle);
                // Exit code may follow as params[2] or after ";".
                let exit_code = params
                    .get(2)
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .and_then(|s| s.parse::<i32>().ok())
                    .or_else(|| {
                        // Some shells send "D;0" as a single param.
                        sub.strip_prefix("D;")
                            .or_else(|| sub.strip_prefix("D"))
                            .and_then(|s| s.parse::<i32>().ok())
                    });
                self.last_exit_code = exit_code;
                self.events.push(StreamEvent::CommandEnd(exit_code));
                log::debug!("OSC 133;D — command finished, exit={exit_code:?}");
            }
            _ => {}
        }
    }
}

impl Perform for BlockCapture {
    fn osc_dispatch(&mut self, params: &[&[u8]], _bell: bool) {
        let Some(&first) = params.first() else { return };
        match first {
            b"7" => self.handle_osc_7(params),
            b"52" => self.clipboard_asks.push(crate::clipboard::asked(params)),
            b"133" => self.handle_osc_133(params),
            b"7501" => self.handle_osc_7501(params),
            b"7770" => self.handle_osc_7770(params),
            _ => {}
        }
    }

    /// `CSI 2 J` clears the screen (content goes to history) and
    /// `CSI 3 J` wipes scrollback — the row tracker must know both:
    /// every absolute row it holds is relative to history length, and
    /// the view decides what to show after a clear.
    fn csi_dispatch(
        &mut self,
        params: &alacritty_terminal::vte::Params,
        intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        // The keyboard mode stack: counted here, so that Flux can
        // keep it short (see `TerminalState::apply_stream_events`).
        if action == 'u' {
            match intermediates {
                [b'>'] => self.events.push(StreamEvent::KeyboardPushed),
                [b'<'] => {
                    let count = params
                        .iter()
                        .next()
                        .and_then(|p| p.first().copied())
                        .unwrap_or(1)
                        .max(1);
                    self.events.push(StreamEvent::KeyboardPopped(count));
                }
                _ => {}
            }
            return;
        }
        if action != 'J' || !intermediates.is_empty() {
            return;
        }
        let first = params.iter().next().and_then(|p| p.first().copied());
        match first {
            Some(2) => self.events.push(StreamEvent::ScreenCleared),
            Some(3) => self.events.push(StreamEvent::HistoryCleared),
            _ => {}
        }
    }

    /// RIS (`ESC c`) resets the whole terminal, history included.
    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        if byte == b'c' && intermediates.is_empty() {
            self.forget_status();
            self.events.push(StreamEvent::Reset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::vte::Parser;

    fn parse_cwd(input: &[u8]) -> Option<PathBuf> {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        parser.advance(&mut capture, input);
        capture.cwd().map(PathBuf::from)
    }

    #[test]
    fn basic_osc_7() {
        let cwd = parse_cwd(b"\x1b]7;file://localhost/tmp\x07");
        assert_eq!(cwd.as_deref(), Some(Path::new("/tmp")));
    }

    #[test]
    fn osc_7_with_spaces() {
        let cwd = parse_cwd(b"\x1b]7;file://localhost/home/user/my%20folder\x07");
        assert_eq!(cwd.as_deref(), Some(Path::new("/home/user/my folder")));
    }

    #[test]
    fn osc_7_no_hostname() {
        let cwd = parse_cwd(b"\x1b]7;file:///Users/matt/src\x07");
        assert_eq!(cwd.as_deref(), Some(Path::new("/Users/matt/src")));
    }

    #[test]
    fn osc_7_with_st_terminator() {
        let cwd = parse_cwd(b"\x1b]7;file://localhost/tmp\x1b\\");
        assert_eq!(cwd.as_deref(), Some(Path::new("/tmp")));
    }

    #[test]
    fn osc_7_updates_on_cd() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        parser.advance(&mut capture, b"\x1b]7;file://localhost/home\x07");
        assert_eq!(capture.cwd(), Some(Path::new("/home")));
        parser.advance(&mut capture, b"\x1b]7;file://localhost/tmp\x07");
        assert_eq!(capture.cwd(), Some(Path::new("/tmp")));
    }

    #[test]
    fn no_osc_7_means_none() {
        let cwd = parse_cwd(b"hello world\n");
        assert_eq!(cwd, None);
    }

    #[test]
    fn osc_133_lifecycle() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();

        assert_eq!(capture.shell_phase(), ShellPhase::Idle);

        parser.advance(&mut capture, b"\x1b]133;A\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Prompt);

        parser.advance(&mut capture, b"\x1b]133;B\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Input);

        parser.advance(&mut capture, b"\x1b]133;C\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Executing);

        parser.advance(&mut capture, b"\x1b]133;D;0\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Idle);
        assert_eq!(capture.last_exit_code(), Some(0));
    }

    #[test]
    fn osc_133_nonzero_exit() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        parser.advance(&mut capture, b"\x1b]133;D;127\x07");
        assert_eq!(capture.last_exit_code(), Some(127));
    }

    #[test]
    fn osc_133_no_exit_code() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        parser.advance(&mut capture, b"\x1b]133;D\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Idle);
        assert_eq!(capture.last_exit_code(), None);
    }

    fn events(input: &[u8]) -> Vec<StreamEvent> {
        let mut capture = BlockCapture::new();
        Parser::new().advance(&mut capture, input);
        capture.take_events()
    }

    #[test]
    fn events_wait_until_they_are_taken() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        assert!(!capture.has_events(), "none at the start");
        parser.advance(&mut capture, b"plain text\r\n");
        assert!(!capture.has_events(), "text is no event");
        parser.advance(&mut capture, b"\x1b]133;A\x07");
        assert!(capture.has_events());
        assert_eq!(capture.take_events(), [StreamEvent::PromptStart]);
        assert!(!capture.has_events(), "taken");
    }

    /// Each sequence the side parser knows, and the near misses it
    /// must let pass.
    #[test]
    fn each_sequence_fires_its_own_event_and_no_other() {
        use StreamEvent as E;
        let cases: [(&[u8], &[E]); 12] = [
            (b"\x1b[>1u", &[E::KeyboardPushed]),
            (b"\x1b[<u", &[E::KeyboardPopped(1)]),
            (b"\x1b[<0u", &[E::KeyboardPopped(1)]),
            (b"\x1b[<3u", &[E::KeyboardPopped(3)]),
            (b"\x1b[?u", &[]),
            (b"\x1b[2J", &[E::ScreenCleared]),
            (b"\x1b[3J", &[E::HistoryCleared]),
            (b"\x1b[J", &[]),
            // Another action with the same number; the same action
            // with a private mark.
            (b"\x1b[2K", &[]),
            (b"\x1b[?2J", &[]),
            (b"\x1b]133;D;7\x07", &[E::CommandEnd(Some(7))]),
            // A mark Flux does not know is not the end of a command.
            (b"\x1b]133;Z\x07", &[]),
        ];
        for (input, expected) in cases {
            assert_eq!(
                events(input),
                expected,
                "{:?}",
                input.escape_ascii().to_string()
            );
        }
    }

    #[test]
    fn an_unknown_mark_leaves_the_phase_alone() {
        let mut capture = BlockCapture::new();
        let mut parser = Parser::new();
        parser.advance(&mut capture, b"\x1b]133;Z;3\x07");
        assert!(!capture.integration_active());
        parser.advance(&mut capture, b"\x1b]133;C\x07\x1b]133;Z;3\x07");
        assert_eq!(capture.shell_phase(), ShellPhase::Executing);
        assert_eq!(capture.last_exit_code(), None);
    }
}
