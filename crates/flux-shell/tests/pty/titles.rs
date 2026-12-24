use crate::running::{PLAIN, Zsh, is_start};

// As themes do it, and one more by the hook that has a name.
const THEIRS: &str = r#"
at_a_prompt() { print -n "\e]0;at a prompt\a" }
before_a_command() { print -n "\e]2;before $1\a" }
precmd_functions+=(at_a_prompt)
preexec_functions+=(before_a_command)
preexec() { print -n "\e]2;by name $1\a" }
a_program() { print -n "\e]2;its own\a"; cat }
"#;

fn title_in_the_pane(zsh: &mut Zsh) -> Option<String> {
    let title = zsh.pane.latest().facts.running?.title?;
    Some(String::from_utf8_lossy(title.as_bytes()).into_owned())
}

// All their hooks before a command run before its start mark, and all
// those before a prompt after the mark of the end.
#[test]
fn a_title_their_theme_sets_is_never_a_commands_and_one_a_program_sets_is() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{THEIRS}")) else {
        return;
    };
    zsh.run("true");
    let set: Vec<&str> = zsh.titles.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(
        set,
        ["at a prompt", "by name true", "before true", "at a prompt"]
    );
    for (title, marks) in &zsh.titles {
        let runs = marks
            .checked_sub(1)
            .is_some_and(|last| is_start(&zsh.moments[last].mark));
        assert!(!runs, "{title} is set while a command runs: {zsh}");
    }

    let marks = zsh.moments.len();
    zsh.send("cat\r");
    zsh.until("its start", |zsh| zsh.moments.len() > marks);
    assert_eq!(title_in_the_pane(&mut zsh), None);
    zsh.send("\x04");
    zsh.until_prompts(3);

    zsh.send("a_program\r");
    zsh.until("its title", |zsh| {
        zsh.titles.iter().any(|(title, _)| title == "its own")
    });
    assert_eq!(title_in_the_pane(&mut zsh).as_deref(), Some("its own"));
    zsh.send("\x04");
    zsh.until_prompts(4);
    assert_eq!(title_in_the_pane(&mut zsh), None);
}
