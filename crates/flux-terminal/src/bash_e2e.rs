//! End-to-end check of Flux's bash integration against a real
//! `/bin/bash` on a PTY: the shell draws no prompt of its own, though
//! the user's rc sets one and a theme sets another before each
//! prompt, and leaves a blank row over each line for the heading Flux
//! draws there, also with the window dragged narrow and wide. Passed
//! over where there is no bash or no PTY.

use crate::login_e2e::{Home, can_run, pane};
use crate::real_shell::{DRAGGED, RUNS, assert_headed, drive};
use crate::state::TerminalState;
use flux_shell::integration::BASH_INTEGRATION;

const BASH: &str = "/bin/bash";

/// Run `RUNS` in a bash whose rc sets a prompt, has a theme set
/// another before each prompt (as starship and oh-my-bash do, from
/// `PROMPT_COMMAND`), then sources Flux's script; the window dragged
/// through `widths` at each prompt. `None` where bash cannot be run.
fn run_bash(widths: &[u16]) -> Option<TerminalState> {
    if !can_run(BASH) {
        return None;
    }
    let home = Home::with_files(&[]);
    let script = home.path().join("flux-integration.bash");
    std::fs::write(&script, BASH_INTEGRATION).unwrap();
    let rc = format!(
        "PS1='own$ '\nPROMPT_COMMAND='PS1=\"theme> \"'\nsource '{}'\n",
        script.display()
    );
    std::fs::write(home.path().join(".bashrc"), rc).unwrap();
    let lines = RUNS.map(|(line, _)| line);
    Some(drive(pane(BASH, false, &home, &[]), &lines, widths))
}

/// Each line run is a block Flux heads: alone on its row, under a
/// blank one, its output under it, and the prompts of the rc and the
/// theme drawn nowhere. (Fails the script that wrapped the user's
/// prompt in the marks: each line's row starts `theme> `.)
#[test]
fn real_bash_draws_no_prompt_and_leaves_a_row_for_the_heading() {
    let Some(state) = run_bash(&[]) else {
        return;
    };
    assert_headed(&state, &RUNS);
}

/// The same with the window dragged narrow and wide at each prompt:
/// bash draws the prompt's last line again, the marks alone, and the
/// blank row and every block stay as they were.
#[test]
fn real_bash_resized_at_each_prompt_keeps_every_block_and_its_output() {
    let Some(state) = run_bash(&DRAGGED) else {
        return;
    };
    assert_headed(&state, &RUNS);
}
