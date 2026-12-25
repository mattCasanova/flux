use crate::running::{HOW, How, PLAIN, Zsh, nonce};

// How often the nonce was written. Each mark holds it once, so more
// is a place it can be read.
fn seen(zsh: &Zsh) -> usize {
    let nonce = nonce();
    zsh.bytes
        .windows(nonce.as_text().len())
        .filter(|bytes| *bytes == nonce.as_text().as_bytes())
        .count()
}

const LOOKING: [&str; 16] = [
    "/usr/bin/env",
    "export -p",
    "export",
    "set",
    "typeset",
    "typeset -p",
    "typeset -p __flux_nonce",
    "typeset -g",
    "functions",
    "print -r -- $PROMPT $PS1 $RPROMPT",
    "print -rl -- ${(kv)parameters}",
    "zle -lL",
    "sched",
    "fc -l",
    "trap; alias; setopt",
    "sh -c 'export -p; set'",
];

// How many marks it sent.
fn signed(zsh: &Zsh) -> usize {
    zsh.moments.len() + zsh.names.len()
}

#[test]
fn the_nonce_is_in_no_list_a_shell_prints_and_in_no_program_it_runs() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for line in LOOKING {
        zsh.run(line);
        assert_eq!(seen(&zsh), signed(&zsh), "{line}");
    }
    // Whoever asks for it by its name has it: zsh hides a value from
    // its lists, and not from that. So the search does find one.
    for line in ["print -r -- $__flux_nonce", "typeset -m '__flux_n*'"] {
        let before = seen(&zsh) - signed(&zsh);
        zsh.run(line);
        assert_eq!(seen(&zsh), signed(&zsh) + before + 1, "{line}");
    }
}

#[test]
fn the_nonce_is_in_no_trace_and_not_exported_where_everything_is() {
    let files = [
        (".zshenv", "setopt all_export\n"),
        (
            ".zshrc",
            "unset HISTFILE\nPS1='> '\nline() { true }\nzle -N zle-line-init line\nset -x\n",
        ),
    ];
    let Some(mut zsh) = Zsh::start(&How {
        files: &files,
        ..HOW
    }) else {
        return;
    };
    zsh.until_prompts(1);
    for line in ["true", "cd /", "false", "", "/usr/bin/env", "export -p"] {
        zsh.run(line);
    }
    assert_eq!(seen(&zsh), signed(&zsh));
    assert!(zsh.moments.len() > 20, "{zsh}");
}

// A `.zshenv` is the first thing of theirs that runs.
#[test]
fn nothing_flux_handed_over_is_there_for_the_first_of_their_files() {
    let files = [
        (".zshenv", "/usr/bin/env > $HOME/env\nset > $HOME/set\n"),
        (".zshrc", PLAIN),
    ];
    for zdotdir in [None, Some("")] {
        let Some(mut zsh) = Zsh::start(&How {
            files: &files,
            zdotdir,
            ..HOW
        }) else {
            return;
        };
        zsh.until_prompts(1);
        let env = zsh.read_home("env");
        assert!(env.contains("HOME="), "{env}");
        assert!(!env.contains("FLUX_") && !env.contains("__flux"), "{env}");
        assert_eq!(env.contains("ZDOTDIR="), zdotdir.is_some(), "{env}");
        assert!(!zsh.read_home("set").contains(nonce().as_text()));
    }
}
