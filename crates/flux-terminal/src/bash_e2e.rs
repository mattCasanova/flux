//! End-to-end check of Flux's bash integration against each real
//! bash here, on a PTY: the shell draws no prompt of its own, though
//! the user's rc sets one and a theme sets another before each
//! prompt, and leaves a blank row over each line for the heading Flux
//! draws there, also with the window dragged narrow and wide. Passed
//! over where there is no bash or no PTY.
//!
//! A Mac's own bash is 3.2 and Linux's is 5, which draws again after a
//! change of width in its own way, so Homebrew's bash is run as well
//! where there is one: the two have parted before.

use crate::login_e2e::{Home, can_run, pane};
use crate::real_shell::{DRAGGED, RUNS, assert_headed, drive};
use crate::state::TerminalState;
use flux_shell::integration::BASH_INTEGRATION;

/// The system's bash, and Homebrew's on Apple silicon and on Intel.
const BASHES: [&str; 3] = ["/bin/bash", "/opt/homebrew/bin/bash", "/usr/local/bin/bash"];

/// Run `RUNS` in a bash whose rc sets a prompt, has a theme set
/// another before each prompt (as starship and oh-my-bash do, from
/// `PROMPT_COMMAND`), then sources Flux's script; the window dragged
/// through `widths` at each prompt; in each bash that can be run.
fn run_bashes(widths: &[u16]) -> Vec<(&'static str, TerminalState)> {
    BASHES
        .into_iter()
        .filter(|bash| can_run(bash))
        .map(|bash| (bash, run_bash(bash, widths)))
        .collect()
}

/// [`run_bashes`] in `bash`.
fn run_bash(bash: &str, widths: &[u16]) -> TerminalState {
    let home = Home::with_files(&[]);
    let script = home.path().join("flux-integration.bash");
    std::fs::write(&script, BASH_INTEGRATION).unwrap();
    let rc = format!(
        "PS1='own$ '\nPROMPT_COMMAND='PS1=\"theme> \"'\nsource '{}'\n",
        script.display()
    );
    std::fs::write(home.path().join(".bashrc"), rc).unwrap();
    let lines = RUNS.map(|(line, _)| line);
    drive(pane(bash, false, &home, &[]), &lines, widths)
}

/// Each bash's blocks are headed as [`assert_headed`] says.
fn each_headed(widths: &[u16]) {
    for (bash, state) in run_bashes(widths) {
        eprintln!("checking {bash}");
        assert_headed(&state, &RUNS);
    }
}

/// Each line run is a block Flux heads: alone on its row, under a
/// blank one, its output under it, and the prompts of the rc and the
/// theme drawn nowhere. (Fails the script that wrapped the user's
/// prompt in the marks: each line's row starts `theme> `.)
#[test]
fn real_bash_draws_no_prompt_and_leaves_a_row_for_the_heading() {
    each_headed(&[]);
}

/// The same with the window dragged narrow and wide at each prompt:
/// bash draws the prompt's last line again, the marks alone, and the
/// blank row and every block stay as they were. (Bash 5 can miss the
/// signal that comes as it shows the prompt and draw nothing; the
/// block is headed all the same.)
#[test]
fn real_bash_resized_at_each_prompt_keeps_every_block_and_its_output() {
    each_headed(&DRAGGED);
}
