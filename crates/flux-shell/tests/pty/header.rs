// The room above a prompt, in a pane with a real zsh whose theme draws
// its own.

use std::time::Instant;

use flux_math::GridSize;

use crate::running::{DEADLINE, STRIP, Zsh};

const THEME: &str = r"unset HISTFILE
setopt prompt_subst
theme() {
  precmd_functions=(${(@)precmd_functions:#theme} theme)
  PROMPT=$'%F{green}theme %1d%f\\n$ '
  RPROMPT='theirs %?'
}
precmd_functions+=(theme)
";

fn until(zsh: &mut Zsh, expected: &[&str], column: u16) {
    let start = Instant::now();
    loop {
        let shown = zsh.shown_with_strips();
        let (_, (at, _)) = zsh.shown_in_the_pane();
        if shown == expected && at == column {
            return;
        }
        assert!(
            start.elapsed() < DEADLINE,
            "{shown:#?}, the cursor in column {at}"
        );
        zsh.more_comes();
    }
}

#[test]
fn nothing_of_a_themes_prompt_shows_and_each_prompt_is_a_strip_and_what_is_typed() {
    let Some(mut zsh) = Zsh::under_strips(THEME) else {
        return;
    };
    until(&mut zsh, &[STRIP], 0);
    zsh.send("print hello");
    until(&mut zsh, &[STRIP, "print hello"], 11);
    zsh.run("");
    let mut shown = vec![STRIP, "print hello", "hello", STRIP];
    until(&mut zsh, &shown, 0);

    zsh.send("for i in 1 2; do\r");
    shown.extend(["for i in 1 2; do", "for>"]);
    until(&mut zsh, &shown, 5);
    zsh.run("print $i; done");
    shown.pop();
    shown.extend(["for> print $i; done", "1", "2", STRIP]);
    until(&mut zsh, &shown, 0);

    zsh.send("half a line");
    shown.push("half a line");
    until(&mut zsh, &shown, 11);
    zsh.interrupt();
    shown.push(STRIP);
    until(&mut zsh, &shown, 0);
    zsh.run("");
    shown.extend(["", STRIP]);
    until(&mut zsh, &shown, 0);

    zsh.send("print a line longer than ten");
    shown.push("print a line longer than ten");
    until(&mut zsh, &shown, 28);
    for (columns, rows, column) in [
        (20, &["print a line longer", "than ten"][..], 8),
        (60, &["print a line longer than ten"], 28),
    ] {
        zsh.resize(GridSize { columns, rows: 24 });
        shown.truncate(
            shown
                .iter()
                .rposition(|row| *row == STRIP)
                .map_or(0, |at| at + 1),
        );
        shown.extend(rows);
        until(&mut zsh, &shown, column);
    }
    assert!(!String::from_utf8_lossy(&zsh.bytes).contains("theirs"));
}

#[test]
fn a_prompt_drawn_again_under_a_jobs_notice_has_its_strip_there() {
    let Some(mut zsh) = Zsh::under_strips(THEME) else {
        return;
    };
    zsh.run("sleep 0.3 &");
    zsh.send("half a line");
    zsh.until_shown_in_the_pane("the notice", |rows, (column, _)| {
        rows.iter().any(|row| row.contains("done")) && column == 11
    });
    let shown = zsh.shown_with_strips();
    let strips = shown.iter().filter(|row| *row == STRIP).count();
    assert_eq!(strips, 2, "{shown:#?}");
    assert_eq!(shown[shown.len() - 2..], [STRIP, "half a line"]);
}

// It draws a prompt worked out while one is there, as some themes do.
const SETS_ITS_OWN: &str = r#"unset HISTFILE
PS1='mine> '
RPS1='right'
sees() { print -r -- "$1 [$PROMPT] [$RPS1]" >> $HOME/log }
before() { sees precmd }
runs() { sees preexec }
precmd_functions=(before)
preexec_functions=(runs)
sets() { PROMPT='late> '; RPS1='later'; zle reset-prompt }
zle -N sets
bindkey '^T' sets
"#;

#[test]
fn their_hooks_see_their_own_prompt_whatever_a_widget_drew_and_that_goes_with_its_line() {
    let Some(mut zsh) = Zsh::under_strips(SETS_ITS_OWN) else {
        return;
    };
    zsh.send("true");
    until(&mut zsh, &[STRIP, "true"], 4);
    zsh.run("");
    for line in ["true", ""] {
        zsh.send("\x14");
        zsh.until_shown_in_the_pane("the widget's", |rows, (column, _)| {
            rows.iter().any(|row| row.ends_with("later")) && column == 6
        });
        zsh.run(line);
        zsh.until_shown_in_the_pane("a prompt with nothing on it", |_, (column, _)| column == 0);
        let shown = zsh.shown_with_strips();
        assert_eq!(shown.last().map(String::as_str), Some(STRIP), "{shown:#?}");
    }
    let mine = |hook: &str| format!("{hook} [mine> ] [right]\n");
    let ran = [mine("preexec"), mine("precmd")].concat();
    let expected = [mine("precmd"), ran.clone(), ran, mine("precmd")].concat();
    assert_eq!(zsh.read_home("log"), expected);
}

#[test]
fn a_prompt_they_made_readonly_stays_under_its_strip_and_every_mark_is_sent() {
    for (readonly, shown) in [
        ("PROMPT", "mine>"),
        ("RPROMPT", "right"),
        ("PROMPT RPROMPT", "mine> right"),
    ] {
        let zshrc =
            format!("unset HISTFILE\nPROMPT='mine> '\nRPROMPT='right'\nreadonly {readonly}\n");
        let Some(mut zsh) = Zsh::under_strips(&zshrc) else {
            return;
        };
        let count = zsh.moments.len();
        zsh.run("print hello");
        zsh.run("");
        assert_eq!(
            zsh.told_since(count),
            ["C print hello", "D 0", "A", "B", "A", "B"],
            "{readonly}"
        );
        let words = |row: &String| row.split_whitespace().collect::<Vec<_>>().join(" ");
        let last: Vec<String> = zsh
            .shown_with_strips()
            .iter()
            .rev()
            .take(2)
            .map(words)
            .collect();
        assert_eq!(last, [shown, STRIP], "{readonly}");
        let written = String::from_utf8_lossy(&zsh.bytes).into_owned();
        assert!(!written.contains("read-only"), "{written}");
    }
}

#[test]
fn a_prompt_after_a_program_died_on_the_alternate_screen_is_on_the_main_one() {
    let Some(mut zsh) = Zsh::under_strips(THEME) else {
        return;
    };
    let dies = r"printf '\e[?1049h\e[Hdrawn'; (exit 9)";
    zsh.run("print hello");
    zsh.run(dies);
    let rows = [STRIP, "print hello", "hello", STRIP, dies, STRIP];
    until(&mut zsh, &rows, 0);
    zsh.run("print more");
    until(
        &mut zsh,
        &[&rows[..], &["print more", "more", STRIP]].concat(),
        0,
    );
}
