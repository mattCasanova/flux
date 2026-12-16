//! What the shell and the program in the pane have said: the modes
//! the program set, its status, the shell's names and directory, and
//! the commands that ran.

use alacritty_terminal::term::TermMode;

use super::{LastCommand, TerminalState};
use crate::blocks::ShellPhase;

/// How the program has asked for keys to be sent to it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a separate keyboard-protocol flag the program sets on its own"
)]
pub struct KeyboardAsked {
    /// Arrow keys in their application form (DECCKM).
    pub app_cursor: bool,
    /// Kitty keyboard protocol: tell apart keys the old sequences
    /// cannot (Shift+Enter from Enter, Ctrl+I from Tab).
    pub tell_apart: bool,
    /// Kitty keyboard protocol: every key as an escape sequence.
    pub all_keys: bool,
    /// Kitty keyboard protocol: send the text a key types with it.
    pub with_text: bool,
}

impl TerminalState {
    /// The program here is seen to be gone: nothing it said stands.
    pub fn forget_program_status(&mut self) {
        self.block_capture.forget_status();
    }

    /// Every name the shell here can run — commands, builtins,
    /// aliases, functions — if its integration has said. `None` for
    /// a shell that tells Flux nothing (then nothing is known to be
    /// missing either).
    #[must_use]
    pub const fn shell_names(&self) -> Option<&std::sync::Arc<std::collections::HashSet<String>>> {
        self.block_capture.names()
    }

    /// True once after the shell's names change.
    pub fn take_shell_names_changed(&mut self) -> bool {
        self.block_capture.take_names_changed()
    }

    /// What the program here says it is doing (OSC 7501), if it has
    /// said anything since the shell's last prompt.
    #[must_use]
    pub fn program_status(&self) -> Option<crate::status::Summary> {
        self.block_capture.status().summary()
    }

    /// True once after the program's word on what it is doing changes.
    pub fn take_program_status_changed(&mut self) -> bool {
        self.block_capture.take_status_changed()
    }

    /// The shell's current working directory, if known via OSC 7.
    /// Returns `None` until the shell emits its first OSC 7 sequence.
    #[must_use]
    pub fn cwd(&self) -> Option<&std::path::Path> {
        self.block_capture.cwd()
    }

    /// Exit codes of the commands that finished since the last call,
    /// oldest first (`None` = the shell did not report one). Draining:
    /// each command is handed out once.
    pub fn take_finished_commands(&mut self) -> Vec<Option<i32>> {
        std::mem::take(&mut self.finished_commands)
    }

    /// The command now running, or the last one that ran, if the
    /// shell marks its commands (OSC 133).
    #[must_use]
    pub const fn last_command(&self) -> Option<&LastCommand> {
        self.last_command.as_ref()
    }

    /// Exit code of the last finished command, if known via OSC 133;D.
    #[must_use]
    pub const fn last_exit_code(&self) -> Option<i32> {
        self.block_capture.last_exit_code()
    }

    /// True when the program on the other end of the PTY is using the
    /// alternate screen buffer — vim, less, man, htop, tmux all set this
    /// bit. It's the single most reliable signal that the user is in a
    /// full-screen program that owns the keyboard.
    #[must_use]
    pub fn is_alt_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// True when the child program has enabled bracketed paste mode — the
    /// terminal should wrap pasted text in `\x1b[200~` / `\x1b[201~` so the
    /// program can distinguish it from typed input. Most shells and vim
    /// enable this by default.
    #[must_use]
    pub fn is_bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    /// True when the child program has requested xterm mouse reporting
    /// (vim with `mouse=a`, htop, …). Local mouse selection defers to
    /// the program in that case.
    #[must_use]
    pub fn wants_mouse_reporting(&self) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE)
    }

    /// True when wheel events over the alt screen should be translated
    /// to arrow keys (DECSET 1007 — on by default in alacritty's mode,
    /// cleared by programs that want raw wheel control).
    #[must_use]
    pub fn alternate_scroll(&self) -> bool {
        self.term.mode().contains(TermMode::ALTERNATE_SCROLL)
    }

    /// True when the program requested the SGR mouse encoding
    /// (DECSET 1006) — modern programs all do; the legacy `\x1b[M`
    /// byte encoding is the fallback.
    #[must_use]
    pub fn sgr_mouse(&self) -> bool {
        self.term.mode().contains(TermMode::SGR_MOUSE)
    }

    /// True when the program wants drag events while a button is held
    /// (DECSET 1002 button-event or 1003 any-event tracking).
    #[must_use]
    pub fn reports_mouse_drag(&self) -> bool {
        self.term
            .mode()
            .intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
    }

    /// True when the program requested hover motion with no button held
    /// (DECSET 1003 any-event tracking only — Claude Code enables this).
    #[must_use]
    pub fn reports_mouse_motion(&self) -> bool {
        self.term.mode().contains(TermMode::MOUSE_MOTION)
    }

    /// What the program has asked of the keyboard: see
    /// [`KeyboardAsked`].
    #[must_use]
    pub fn keyboard_asked(&self) -> KeyboardAsked {
        let mode = self.term.mode();
        KeyboardAsked {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            tell_apart: mode.contains(TermMode::DISAMBIGUATE_ESC_CODES),
            all_keys: mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC),
            with_text: mode.contains(TermMode::REPORT_ASSOCIATED_TEXT),
        }
    }

    /// True when the application cursor-keys mode is active (DECCKM) —
    /// arrow keys must then be encoded as `\x1bOA`-style sequences.
    #[must_use]
    pub fn app_cursor_keys(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    /// True once shell integration has produced any OSC 133 marker on
    /// this terminal.
    #[must_use]
    pub const fn integration_active(&self) -> bool {
        self.block_capture.integration_active()
    }

    /// True while a command is running (between OSC 133;C and 133;D).
    /// Keyboard routing sends keys straight to the PTY during this
    /// window so interactive programs that never touch the alt screen
    /// (sudo prompts, REPLs) receive keystrokes directly.
    #[must_use]
    pub fn is_executing(&self) -> bool {
        self.block_capture.integration_active()
            && self.block_capture.shell_phase() == ShellPhase::Executing
    }
}
