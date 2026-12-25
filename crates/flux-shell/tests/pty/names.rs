use crate::running::{HOW, How, PLAIN, Zsh};

fn said(zsh: &Zsh, nth: usize) -> Vec<String> {
    let names = String::from_utf8(zsh.names[nth].0.as_bytes().to_vec()).expect("text");
    names.split(' ').map(str::to_owned).collect()
}

fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|one| one == name)
}

#[test]
fn a_shell_says_every_name_it_can_run_before_its_first_prompt_and_as_they_change() {
    let zshrc = format!(
        "{PLAIN}alias gs='git status'\nalias 'a b'=ls\nmine() {{ : }}\n_hidden() {{ : }}\npath+=(~/bin)\n"
    );
    let how = How {
        files: &[(".zshrc", &zshrc), ("bin/keep", "")],
        ..HOW
    };
    let Some(mut zsh) = Zsh::start(&how) else {
        return;
    };
    zsh.until_prompts(1);
    let first = said(&zsh, 0);
    for name in ["ls", "cd", "if", "[[", "gs", "mine"] {
        assert!(has(&first, name), "{name}");
    }
    for name in ["_hidden", "a", "b", "git status", "__flux_send"] {
        assert!(!has(&first, name), "{name}");
    }
    assert_eq!(zsh.names[0].1, 1, "after its folder, and before the prompt");
    zsh.run("true");
    zsh.run("ls >/dev/null");
    assert_eq!(zsh.names.len(), 1, "the same are not said again");
    zsh.run("alias new=ls");
    assert!(has(&said(&zsh, 1), "new"));
    // One put there by another program: a folder's time is in whole seconds.
    zsh.run("touch -t 203001010000 ~/bin; print -r '#!/bin/sh' > ~/bin/made; chmod +x ~/bin/made; touch -t 203101010000 ~/bin");
    assert!(has(&said(&zsh, 2), "made"));
}
