//! End-to-end check of Flux's setup line, `source '…/flux-integration.<shell>'`,
//! which the app sends at startup where it has no hidden way in
//! (bash and fish; zsh when its ZDOTDIR bootstrap cannot be written).
//!
//! Where the user's rc sources the script already, its hooks are live
//! when the shell reads that line. The line must then get no block: a
//! command sent before the shell has read it would give its line to
//! that block, and keep none itself. Fish is not run here: its script
//! does the same, and says how.

use std::time::Instant;

use crate::login_e2e::{Home, can_run, pane, read_until};
use crate::state::{Rerun, TerminalState};
use flux_shell::integration::{BASH_INTEGRATION, ZSH_INTEGRATION};
use flux_types::ResolvedTheme;

/// A shell to run, the rc it reads in its home, and Flux's script
/// for it.
struct Shell {
    path: &'static str,
    rc: &'static str,
    script: &'static str,
    name: &'static str,
}

/// Starts `shell` in a home whose rc sources Flux's script from a
/// folder with a space in its name. Sends the setup line as the app
/// does, and `echo early` before the shell has read it; once that
/// has run, `then` if given, as the user would type it. The state
/// once all have run. `None` where the shell cannot be run.
fn early_command(shell: &Shell, then: Option<&str>) -> Option<TerminalState> {
    if !can_run(shell.path) {
        return None;
    }
    let home = Home::with_files(&[]);
    let folder = home.path().join("flux shell");
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join(format!("flux-integration.{}", shell.name));
    std::fs::write(&script, shell.script).unwrap();
    let rc = format!("PS1='$ '\nsource '{}'\n", script.display());
    std::fs::write(home.path().join(shell.rc), rc).unwrap();
    let mut pty = pane(shell.path, false, &home, &[("ZDOTDIR", home.path())]);
    pty.write(format!("source '{}'\n", script.display()).as_bytes())
        .unwrap();
    pty.write(b"echo early\r").unwrap();
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.submitted("echo early");
    read_until(pty.as_ref(), |bytes| {
        state.process_bytes(bytes, Instant::now());
        state.tracker_live_prompt().is_some() && early_has_run(&state)
    });
    if let Some(line) = then {
        let prompt = state.tracker_live_prompt();
        pty.write(format!("{line}\r").as_bytes()).unwrap();
        state.submitted(line);
        read_until(pty.as_ref(), |bytes| {
            state.process_bytes(bytes, Instant::now());
            state
                .tracker_live_prompt()
                .is_some_and(|now| Some(now) != prompt)
        });
    }
    pty.write(b"exit\r").unwrap();
    read_until(pty.as_ref(), |_| false);
    Some(state)
}

/// How many blocks have ended.
fn closed(state: &TerminalState) -> usize {
    state
        .debug_spans()
        .iter()
        .filter(|span| span.is_closed())
        .count()
}

/// Bash and zsh, the shells run here.
fn shells() -> [Shell; 2] {
    [
        Shell {
            path: "/bin/bash",
            rc: ".bashrc",
            script: BASH_INTEGRATION,
            name: "bash",
        },
        Shell {
            path: "/bin/zsh",
            rc: ".zshrc",
            script: ZSH_INTEGRATION,
            name: "zsh",
        },
    ]
}

/// Whether a block has ended whose output is `echo early`'s.
fn early_has_run(state: &TerminalState) -> bool {
    state.debug_spans().iter().any(|span| {
        span.is_closed()
            && span
                .output_start
                .is_some_and(|row| state.debug_row_text_abs(row) == "early")
    })
}

/// Bash and zsh whose rc sources Flux's script give its setup line
/// no start and no end: the one block is `echo early`'s, and it keeps
/// its line. (Fails the scripts as they were: the setup line's block
/// kept "echo early", and `echo early`'s kept none.)
#[test]
fn the_setup_line_makes_no_block_and_a_command_before_it_keeps_its_line() {
    for shell in &shells() {
        let Some(state) = early_command(shell, None) else {
            continue;
        };
        let spans = state.debug_spans();
        assert_eq!(closed(&state), 1, "{}: {spans:?}", shell.path);
        let rerun = state.block_to_rerun();
        assert!(
            matches!(&rerun, Rerun::Line { line, .. } if line == "echo early"),
            "{}: {rerun:?}",
            shell.path
        );
    }
}

/// Only Flux's own setup line is passed over: a `source` line the
/// user types after it gets a block of its own, which keeps its line.
/// (Fails a script that takes any `source` line for the setup line:
/// the shell draws its next prompt with no block for that line.)
#[test]
fn a_source_line_of_the_users_is_a_block_of_its_own() {
    for shell in &shells() {
        let Some(state) = early_command(shell, Some("source /dev/null")) else {
            continue;
        };
        let spans = state.debug_spans();
        assert_eq!(closed(&state), 2, "{}: {spans:?}", shell.path);
        let rerun = state.block_to_rerun();
        assert!(
            matches!(&rerun, Rerun::Line { line, .. } if line == "source /dev/null"),
            "{}: {rerun:?}",
            shell.path
        );
    }
}
