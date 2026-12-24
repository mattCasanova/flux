use crate::running::{Zsh, is_start};

const TWO: &str = "unset HISTFILE\nPS1='> '\n[[ -n $INNER ]] && PS1='inner> '\n";

// Each is a plain program to the shell that runs it: its prompts and
// commands send nothing, and its whole life is one command.
#[test]
fn a_shell_started_by_hand_sends_no_mark_and_is_one_command() {
    for line in [
        "INNER=1 /bin/zsh",
        "INNER=1 /bin/zsh -l",
        "INNER=1 script -q /dev/null /bin/zsh",
        "(INNER=1 /bin/zsh; true)",
    ] {
        let Some(mut zsh) = Zsh::at_a_prompt(TWO) else {
            return;
        };
        let count = zsh.moments.len();
        zsh.send(format!("{line}\r"));
        zsh.until_shown("inner>");
        zsh.send("print in''side ${+__flux_nonce}\r");
        zsh.until_shown("inside 0");
        zsh.send("exit\r");
        zsh.until_prompts(2);
        assert_eq!(
            zsh.told_since(count),
            [format!("C {line}").as_str(), "D 0", "A", "B"]
        );
    }
}

#[test]
fn a_shell_put_in_this_ones_place_is_plain_from_there() {
    let Some(mut zsh) = Zsh::at_a_prompt(TWO) else {
        return;
    };
    zsh.send("INNER=1 exec /bin/zsh\r");
    zsh.until_shown("inner>");
    zsh.send("print in''side\r");
    zsh.until_shown("inside");
    assert!(is_start(&zsh.moments.last().expect("a mark").mark), "{zsh}");
}

#[test]
fn a_subshell_and_what_a_command_substitutes_send_nothing_of_their_own() {
    let Some(mut zsh) = Zsh::at_a_prompt(TWO) else {
        return;
    };
    let count = zsh.moments.len();
    let line = "(cd /; true); x=$(cd /; print y) && print $x | cat";
    zsh.run(line);
    assert_eq!(
        zsh.told_since(count),
        [format!("C {line}").as_str(), "D 0", "A", "B"]
    );
}
