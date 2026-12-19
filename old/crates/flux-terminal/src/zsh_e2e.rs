//! End-to-end check of the semantic stream against a real `zsh`.
//!
//! The unit tests in `state.rs` fake the OSC 133 byte stream. This one
//! runs `/bin/zsh` on a PTY with Flux's actual integration script
//! (loaded through the ZDOTDIR bootstrap, exactly as the app does),
//! runs a few commands, and checks that `TerminalState` ends up with
//! the spans, rows and exit codes a user would see. Skips (passes) if
//! there is no `/bin/zsh`.

use std::path::Path;

use crate::login_e2e::{Home, can_run, pane};
use crate::real_shell::{DRAGGED, RUNS, assert_headed, drive};
use crate::state::TerminalState;

const ZSH: &str = "/bin/zsh";

/// A home of its own for the shell, with Flux's integration loaded
/// through the ZDOTDIR bootstrap (mirroring `App::write_zsh_bootstrap`).
/// Gives the folder that holds it all, the home, and the ZDOTDIR.
pub(crate) fn hermetic_home() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let zdot = dir.path().join("zdot");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&zdot).unwrap();
    let script = dir.path().join("flux-integration.zsh");
    std::fs::write(&script, flux_shell::integration::ZSH_INTEGRATION).unwrap();
    let bootstrap = flux_shell::integration::ZSH_BOOTSTRAP_TEMPLATE
        .replace("__FLUX_INTEGRATION_PATH__", &script.display().to_string());
    std::fs::write(zdot.join(".zshenv"), bootstrap).unwrap();
    // A fixed-width prompt (`%~` would not collapse to `~` here: the
    // temp HOME sits behind macOS's /var → /private/var symlink).
    std::fs::write(home.join(".zshrc"), "PS1='%# '\n").unwrap();
    (dir, home, zdot)
}

/// Runs `commands` one prompt at a time and returns the terminal state
/// after the shell exits.
fn drive_zsh(commands: &[&str]) -> Option<TerminalState> {
    drive_zsh_resized(commands, &[])
}

/// The same, the window dragged through `widths` at each prompt
/// before its command is sent, and the shell's redraws taken.
fn drive_zsh_resized(commands: &[&str], widths: &[u16]) -> Option<TerminalState> {
    if !can_run(ZSH) {
        return None;
    }
    let (home, zdot) = Home::for_zsh();
    // (Whoever runs the tests may have a ZDOTDIR of their own, kept
    // by a Flux they run them in: an empty one is none.)
    let env = [
        ("ZDOTDIR", zdot.as_path()),
        ("FLUX_ORIG_ZDOTDIR", Path::new("")),
    ];
    Some(drive(pane(ZSH, false, &home, &env), commands, widths))
}

#[test]
fn real_zsh_session_yields_spans_rows_and_exit_codes() {
    let Some(state) = drive_zsh(&["true", "false", "printf 'x\\ny\\n'"]) else {
        return;
    };
    let spans = state.debug_spans();
    // three closed cycles; `exit` never reaches a new prompt.
    assert!(spans.len() >= 3, "expected ≥3 spans, got {spans:?}");
    let closed: Vec<_> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 3, "three closed spans: {spans:?}");

    let (t, f, p) = (closed[0], closed[1], closed[2]);
    assert_eq!(t.exit_code, Some(0), "true → 0");
    assert_eq!(f.exit_code, Some(1), "false → 1");
    assert_eq!(p.exit_code, Some(0), "printf → 0");

    // Header rows carry the prompt + echo; output rows are exactly the
    // two printf lines.
    let header = state.debug_row_text_abs(t.prompt_start);
    assert!(header.ends_with("true"), "true header row: {header:?}");
    let header = state.debug_row_text_abs(f.prompt_start);
    assert!(header.ends_with("false"), "false header row: {header:?}");
    let out_start = p.output_start.expect("printf has output");
    assert_eq!(
        p.end.unwrap() - out_start,
        2,
        "printf: two output rows: {p:?}"
    );
    assert_eq!(state.debug_row_text_abs(out_start), "x");
    assert_eq!(state.debug_row_text_abs(out_start + 1), "y");
    // The shell draws no prompt, Flux heads the block: the prompt ends
    // where it starts, and the row over it is blank, for the heading.
    assert_eq!(t.prompt_end, Some((t.prompt_start, 0)));
    assert_eq!(state.debug_row_text_abs(t.prompt_start - 1), "");
    // Each header is exactly one row: C fired on the row after the echo.
    assert_eq!(t.output_start, Some(t.prompt_start + 1));
}

/// A real zsh tells Flux what it can run, and tells it again when
/// that changes: an alias and a function made at the prompt are
/// known by the next one; private (`_name`) functions are left out.
#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "`{ : }` is a zsh function body typed at the prompt, not a format string"
)]
fn real_zsh_reports_the_names_it_can_run() {
    let Some(state) = drive_zsh(&[
        "alias fluxalias='echo hi'",
        "fluxfunc() { : }; _fluxprivate() { : }",
        "true",
    ]) else {
        return;
    };
    let names = state.shell_names().expect("zsh said what it can run");
    for known in ["ls", "cd", "if", "fluxalias", "fluxfunc"] {
        assert!(names.contains(known), "{known} is missing");
    }
    assert!(!names.contains("_fluxprivate"));
    assert!(!names.iter().any(|name| name.starts_with("__flux")));
    assert!(names.len() > 100, "only {} names", names.len());
}

/// A program installed after the shell started is known by the next
/// prompt (zsh itself would not see it before `rehash`), and one
/// alias swapped for another — the count unchanged — is too.
#[test]
fn real_zsh_notices_a_new_program_and_a_swapped_alias() {
    let bin = tempfile::tempdir().expect("tempdir");
    let dir = bin.path().display().to_string();
    let Some(state) = drive_zsh(&[
        &format!("path+=({dir}); alias fluxone=ls"),
        // (A folder's change time is kept in whole seconds: the new
        // file must land in a later one than the last look.)
        &format!("sleep 1.1; print '#!/bin/sh' > {dir}/fluxnewtool; chmod +x {dir}/fluxnewtool"),
        "unalias fluxone; alias fluxtwo=ls",
        "true",
    ]) else {
        return;
    };
    let names = state.shell_names().expect("zsh said what it can run");
    assert!(names.contains("fluxnewtool"), "the new program is missing");
    assert!(names.contains("fluxtwo") && !names.contains("fluxone"));
}

/// A window dragged narrow and wide again at each prompt: every block
/// is kept with its output, its header holds its command alone, and
/// the row over it is blank. The shell draws no prompt, so its
/// redraws leave nothing behind.
#[test]
fn real_zsh_resized_at_each_prompt_keeps_every_block_and_its_output() {
    let Some(state) = drive_zsh_resized(&RUNS.map(|(line, _)| line), &DRAGGED) else {
        return;
    };
    assert_headed(&state, &RUNS);
}
