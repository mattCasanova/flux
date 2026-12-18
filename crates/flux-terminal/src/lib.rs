//! Terminal state, PTY management, and ANSI parsing for Flux.
//!
//! This crate wraps `alacritty_terminal` and portable-pty behind a clean
//! interface. No GPU code — produces [`flux_types::TerminalGrid`] for the
//! renderer to consume.

#[cfg(test)]
mod bash_e2e;
mod blocks;
pub mod clipboard;
pub mod domain;
pub mod links;
pub mod local_domain;
#[cfg(test)]
mod login_e2e;
pub mod pty;
#[cfg(test)]
mod real_shell;
#[cfg(test)]
mod setup_line_e2e;
mod spans;
pub mod state;
pub mod status;
#[cfg(test)]
mod zsh_e2e;

pub use domain::{Domain, DomainId, PaneId, Pty, SpawnSpec};
pub use local_domain::LocalDomain;

/// The terminal's input mode — determines where keystrokes go.
#[derive(Debug, Clone, Copy)]
pub enum InputMode {
    /// Input editor captures keystrokes. Normal operation.
    Editor,
    /// Forward all keys directly to PTY (vim, ssh, fzf, etc.)
    Passthrough,
}
