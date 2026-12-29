// A person's own hooks, prompt and line editor, beside Flux's.

use flux_marks::ShellMark;

use flux_shell::submit_bytes;

use crate::running::{HOW, How, PLAIN, Zsh, is_end, is_prompt_end, is_start};

// Each prompt is numbered, so a shell with no marks can be waited for
// too. With marks none of it is shown.
const NUMBERED: &str = "unset HISTFILE
setopt prompt_subst
PS1='$n:%?> '
n=0
count() { (( ++n )) }
precmd_functions+=(count)
";
const NO_EDITOR: &str = "unsetopt zle\n";

const NONE: [&str; 0] = [];

struct Ran {
    log: String,
    rows: Vec<String>,
    told: Vec<String>,
}

// The rows of a shell with no marks, with no prompt before what is typed.
fn without_its_prompt(row: &str) -> String {
    let numbered = row.split_once("> ").or_else(|| row.split_once('>'));
    let is_a_prompt = |start: &str| {
        start
            .split_once(':')
            .is_some_and(|(n, code)| n.parse::<u8>().is_ok() && code.parse::<u8>().is_ok())
    };
    match numbered {
        Some((start, typed)) if is_a_prompt(start) => typed.to_owned(),
        _ => row.to_owned(),
    }
}

// At its prompt of this number, and reading what is typed.
fn until_prompt(zsh: &mut Zsh, number: usize, marked: bool, has_an_editor: bool) {
    if !marked {
        zsh.until_shown(&format!("{number}:"));
    } else if has_an_editor {
        zsh.until_prompts(number);
    } else {
        zsh.until("a prompt's start", |zsh| {
            zsh.told().iter().filter(|word| *word == "A").count() >= number
        });
    }
}

// As a person does, or as Flux's box.
type Sent = fn(&str) -> Vec<u8>;

fn typed(line: &str) -> Vec<u8> {
    format!("{line}\r").into_bytes()
}

fn submitted(line: &str) -> Vec<u8> {
    submit_bytes(0, line.as_bytes(), None)
}

fn ran(marked: bool, zshrc: &str, lines: &[&str]) -> Option<Ran> {
    ran_by(marked, typed, zshrc, lines)
}

fn ran_by(marked: bool, sent: Sent, zshrc: &str, lines: &[&str]) -> Option<Ran> {
    let mut zsh = Zsh::start(&How {
        files: &[(".zshrc", &format!("{NUMBERED}{zshrc}"))],
        marked,
        ..HOW
    })?;
    let has_an_editor = !zshrc.contains(NO_EDITOR);
    until_prompt(&mut zsh, 1, marked, has_an_editor);
    for (line, prompt) in lines.iter().zip(2..) {
        zsh.send(sent(line));
        until_prompt(&mut zsh, prompt, marked, has_an_editor);
    }
    // Read once the shell has ended: a prompt that is drawn may have
    // hooks of its own yet to write.
    zsh.send("exit\r");
    zsh.until_ended();
    assert_eq!(marked, !zsh.moments.is_empty());
    let mut rows = zsh.rows();
    if !marked {
        rows = rows.iter().map(|row| without_its_prompt(row)).collect();
    }
    // The one option of theirs that Flux sets.
    let log = zsh.read_home("log").replace("nopromptsp\n", "");
    Some(Ran {
        log,
        rows,
        told: zsh.told(),
    })
}

fn the_same_with_flux_and_without(zshrc: &str, lines: &[&str]) -> Option<Ran> {
    let with = ran(true, zshrc, lines)?;
    let without = ran(false, zshrc, lines)?;
    assert_eq!(with.log, without.log);
    assert_eq!(with.rows, without.rows);
    // With no line editor there is none to take a submit.
    if !zshrc.contains(NO_EDITOR) {
        let by_submits = ran_by(true, submitted, zshrc, lines)?;
        assert_eq!(by_submits.log, without.log, "submitted");
        assert_eq!(by_submits.rows, without.rows, "submitted");
        let mut told = by_submits.told;
        told.retain(|word| word != "R 0 taken");
        assert_eq!(told, with.told, "submitted");
    }
    Some(with)
}

const LINES: [&str; 13] = [
    "true one",
    "false two",
    "print -r -- \"[$_] $?\"",
    "",
    "(exit 9)",
    "no-such-command three",
    "print -r -- \"[$_] $?\"",
    "false | true four",
    "print -r -- \"[$_] $? $pipestatus\"",
    "true | false | (exit 5)",
    "",
    "print -r -- \"[$_] $? $pipestatus\"",
    "(exit 6) | cat -",
];

#[test]
fn hooks_and_prompts_see_the_code_and_the_last_word_they_would_without_flux() {
    let zshrc = r#"
says() { print -r -- "$1 $? [$_] ${#argv}" >> $HOME/log }
before() { print -r -- "before $? $pipestatus [$_]" >> $HOME/log }
after() { print -r -- "after $? [$_]" >> $HOME/log }
precmd() { print -r -- "precmd $? [$_]" >> $HOME/log }
runs() { print -r -- "runs $? $pipestatus [$_] [$1] [$2]" >> $HOME/log }
line() { print -r -- "line $? $CONTEXT $WIDGET [$BUFFER]" >> $HOME/log }
precmd_functions=(before $precmd_functions after)
preexec_functions+=(runs)
zle -N zle-line-init line
"#;
    let Some(ran) = the_same_with_flux_and_without(zshrc, &LINES) else {
        return;
    };
    assert!(ran.log.contains("after 9"), "{}", ran.log);
    assert!(ran.log.contains("line"), "{}", ran.log);
}

// Every option a person may have that changes what a script means.
#[test]
fn a_persons_options_are_theirs_in_their_hooks_and_never_reach_fluxs() {
    let options = "ksh_arrays sh_word_split no_unset err_return warn_create_global \
        warn_nested_var all_export no_clobber append_create glob_subst null_glob csh_null_glob rc_quotes \
        no_function_argzero ksh_glob sh_glob posix_builtins no_short_loops no_equals \
        c_bases octal_zeroes ignore_braces ignore_close_braces pipe_fail";
    let zshrc = format!(
        r#"
shows() {{ setopt >> $HOME/log; print -r -- "$?" >> $HOME/log }}
line() {{ setopt >> $HOME/log }}
precmd_functions+=(shows)
preexec_functions+=(shows)
zle -N zle-line-init line
setopt {options}
"#
    );
    let Some(ran) = the_same_with_flux_and_without(&zshrc, &LINES) else {
        return;
    };
    assert!(ran.log.contains("ksharrays"), "{}", ran.log);
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}setopt {options}\n")) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("cd /; false");
    assert_eq!(
        zsh.told_since(count),
        ["C cd /; false", "D 1", "F /", "A", "B"]
    );
}

// A shell set to end at the first failure lives on after one that is
// not counted (`!`, or an interrupt at the prompt), though its code
// is there for each hook: handing the code on must not be a failure.
#[test]
fn a_code_handed_on_is_no_failure_of_now() {
    let widget = "\nline() { true }\nzle -N zle-line-init line\n";
    for beside in ["", widget] {
        let zshrc =
            format!("trap 'print z >> $HOME/log' ZERR\nsetopt err_exit err_return\n{beside}");
        let lines = ["! true", "", "if false | true; then ! true; fi", "! true"];
        let Some(ran) = the_same_with_flux_and_without(&zshrc, &lines) else {
            return;
        };
        assert_eq!(ran.log, "", "no failure is told to their trap");
        assert!(ran.told.contains(&"D 1".to_owned()), "{:?}", ran.told);
    }
}

#[test]
fn a_trace_shows_nothing_of_fluxs() {
    let zshrc = "PS4='+trace '\n";
    let lines = ["set -x", "true", "false", "", "false | true", "set +x"];
    // Sorted, as the two sides of a pipeline are traced in either
    // order.
    let sorted = |marked| {
        ran(marked, zshrc, &lines).map(|ran| {
            let mut rows = ran.rows;
            rows.sort();
            rows
        })
    };
    let (Some(with), Some(without)) = (sorted(true), sorted(false)) else {
        return;
    };
    assert_eq!(with, without);
    // And beside a widget of theirs, one line: the call that hands
    // it on.
    let widget = "PS4='+trace '\nline() { true }\nzle -N zle-line-init line\n";
    let Some(ran) = ran(true, widget, &lines) else {
        return;
    };
    for row in ran.rows.iter().filter(|row| row.contains("flux")) {
        assert_eq!(row.trim_end(), "+trace zle __flux_their_line_init --");
    }
}

// Set as a theme sets it: anew at each prompt, its hook put last each
// time, printing before the prompt it makes.
#[test]
fn a_theme_that_puts_itself_last_at_each_prompt_is_still_before_the_mark() {
    let theme = "unset HISTFILE
theme() {
  precmd_functions=(${(@)precmd_functions:#theme} theme)
  print 'from the theme'
  PROMPT='theme %1d> '
}
precmd_functions+=(theme)
";
    let Some(mut zsh) = Zsh::at_a_prompt(theme) else {
        return;
    };
    zsh.run("cd /");
    zsh.run("print hello");
    for (place, moment) in zsh.moments.iter().enumerate() {
        match moment.mark {
            ShellMark::PromptStart => {
                assert_eq!(moment.screen[moment.row - 1], "from the theme", "{place}");
            }
            ShellMark::CommandEnd { .. } => {
                assert_ne!(moment.screen[moment.row - 1], "from the theme", "{place}");
            }
            ShellMark::PromptEnd => assert_eq!(moment.column, 0, "{place}"),
            ShellMark::CommandStart(_)
            | ShellMark::Folder(_)
            | ShellMark::LineGoesOn
            | ShellMark::Names(_)
            | ShellMark::Reply(_) => {}
        }
    }
    assert_eq!(zsh.told_since(3).len(), 9, "{zsh}");
    assert!(
        !zsh.rows().iter().any(|row| row.contains("theme /")),
        "{zsh}"
    );
    // It is theirs still, for a command that looks.
    zsh.run("print -r -- \"[$PROMPT]\"");
    assert!(zsh.rows().contains(&"[theme %1d> ]".to_owned()), "{zsh}");
}

#[test]
fn files_that_set_the_lists_of_hooks_anew_do_not_lose_fluxs() {
    let zshrc = format!(
        "{PLAIN}a() {{ : }}\nprecmd_functions=(a)\npreexec_functions=(a)\nchpwd_functions=(a)\n"
    );
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("true");
    assert_eq!(zsh.told_since(count), ["C true", "D 0", "A", "B"]);
    // From the prompt too: the command that did it still ends, and
    // the next is whole.
    zsh.run("precmd_functions=() preexec_functions=()");
    zsh.run("false");
    assert_eq!(
        zsh.told_since(count + 4),
        [
            "C precmd_functions=() preexec_functions=()",
            "D 0",
            "A",
            "B",
            "C false",
            "D 1",
            "A",
            "B"
        ]
    );
}

// zsh runs no hook after one with a fault of that kind. Its mark is
// then late, after the prompt and not before it.
#[test]
fn a_hook_of_theirs_that_fails_loses_no_mark() {
    let zshrc =
        format!("{PLAIN}bad() {{ print bad; : ${{nothing:?at all}} }}\nprecmd_functions+=(bad)\n");
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("false");
    zsh.run("");
    assert_eq!(
        zsh.told_since(count),
        ["C false", "D 1", "A", "B", "A", "B"]
    );
    let end = zsh.last(is_end);
    assert_eq!(end.screen[end.row - 1], "false", "before the hook ran");
    assert!(!zsh.rows().iter().any(|row| row.contains('>')), "{zsh}");
}

// zsh runs neither the hooks after it nor the command.
#[test]
fn a_hook_of_theirs_that_stops_the_command_starts_none() {
    let zshrc = format!("{PLAIN}bad() {{ : ${{nothing:?at all}} }}\npreexec_functions+=(bad)\n");
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("print r''an");
    assert_eq!(zsh.told_since(count), ["A", "B"]);
    assert!(!zsh.rows().contains(&"ran".to_owned()), "{zsh}");
}

#[test]
fn what_their_hooks_print_before_a_command_is_before_its_start() {
    let zshrc = format!("{PLAIN}says() {{ print 'before it' }}\npreexec_functions+=(says)\n");
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    zsh.run("true");
    zsh.run("true");
    let start = zsh.last(is_start);
    assert_eq!(start.screen[start.row - 1], "before it");
}

#[test]
fn a_line_editors_hook_of_theirs_is_called_once_a_prompt_and_as_theirs() {
    let zshrc = format!(
        r#"{PLAIN}line() {{ print -r -- "$WIDGET $CONTEXT $options[shwordsplit]" >> $HOME/log }}
setopt sh_word_split
zle -N zle-line-init line
"#
    );
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    zsh.run("true");
    // Another set at the prompt is kept in its turn.
    zsh.run("zle -N zle-line-init other; other() { print other >> $HOME/log }");
    zsh.run("true");
    zsh.run("true");
    let log = zsh.read_home("log");
    let mine = "zle-line-init start on";
    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        [mine, mine, "other", "other", "other"]
    );
    assert_eq!(zsh.told().iter().filter(|word| *word == "B").count(), 5);
}

// zsh's own way for several to share the hook, which takes in the
// one it finds there: Flux's, which then calls it.
#[test]
fn hooks_added_the_shared_way_and_fluxs_do_not_call_each_other_for_ever() {
    let zshrc = format!("{PLAIN}autoload -Uz add-zle-hook-widget\n");
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    zsh.run("a() { print a >> log }; b() { print b >> log }; add-zle-hook-widget line-init a");
    let count = zsh.moments.len();
    zsh.run("add-zle-hook-widget line-init b");
    zsh.run("");
    zsh.run("");
    assert_eq!(zsh.told_since(count + 2), ["A", "B"].repeat(3));
    let log = zsh.read_home("log");
    let words: Vec<&str> = log.lines().collect();
    assert_eq!(words, ["a", "a", "b", "a", "b", "a", "b"]);
}

// As iTerm2's script does, on the same OSC: in the prompt, and from
// hooks of its own.
#[test]
fn marks_another_terminals_script_sends_are_none_of_fluxs() {
    let zshrc = r"unset HISTFILE
iterm_precmd() {
  printf '\e]133;D;%s\a' $?
  printf '\e]1337;CurrentDir=%s\a' $PWD
  PS1=$'%{\e]133;A\a%}> %{\e]133;B\a%}'
}
iterm_preexec() { printf '\e]133;C;\a' }
precmd_functions+=(iterm_precmd)
preexec_functions+=(iterm_preexec)
";
    let Some(mut zsh) = Zsh::at_a_prompt(zshrc) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("false");
    assert_eq!(zsh.told_since(count), ["C false", "D 1", "A", "B"]);
    assert_eq!(zsh.last(is_prompt_end).up_to_the_cursor(), "");
}

// Once for each function of Flux's that zsh calls, and not once for
// each line of them.
#[test]
fn a_debug_trap_of_theirs_runs_a_few_times_a_prompt_and_is_still_set() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("trap 'print d >> $HOME/log' DEBUG");
    zsh.run("true");
    let before = zsh.read_home("log").lines().count();
    zsh.run("true");
    let after = zsh.read_home("log").lines().count();
    // Once for each function Flux calls, and not once for each line of
    // them. Ubuntu's zshrc adds hooks of its own, so a prompt there is
    // more than a Mac's.
    assert!((1..=80).contains(&(after - before)), "{before} {after}");
    zsh.run("trap");
    zsh.until_shown("DEBUG");
}

// Continuation lines and a `vared` start the line editor too.
#[test]
fn only_a_prompt_for_a_command_ends_with_a_mark() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.send("x=old; vared -p 'edit: ' x\r");
    zsh.until_shown("edit: old");
    zsh.send("er\r");
    zsh.until_prompts(2);
    assert_eq!(zsh.told_since(count)[1..], ["D 0", "A", "B"]);
}

// What is due in it at once is looked at in the order it was asked
// for, theirs and Flux's, and what is due later stays on the list.
#[test]
fn their_own_entries_in_sched_run_as_they_would_and_flux_leaves_none() {
    let zshrc = r#"
asks() { sched +0 'print -r -- "due $?" >> $HOME/log' }
precmd_functions+=(asks)
"#;
    let lines = ["false", "sched", "sched +10000 later", "sched | wc -l"];
    let Some(ran) = the_same_with_flux_and_without(zshrc, &lines) else {
        return;
    };
    assert_eq!(ran.log.lines().nth(1), Some("due 1"));
}

#[test]
fn a_command_run_again_from_history_is_said_as_it_was_asked_for() {
    let lines = ["print one", "r", "fc -e -", "r one=two"];
    let Some(_same) = the_same_with_flux_and_without("", &lines) else {
        return;
    };
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for line in lines {
        zsh.run(line);
    }
    let said: Vec<String> = zsh
        .told()
        .into_iter()
        .filter(|word| word.starts_with("C "))
        .collect();
    assert_eq!(said, ["C print one", "C r", "C fc -e -", "C r one=two"]);
}

// Then nothing of zsh's is called once a prompt is drawn: where
// typing starts is never said.
#[test]
fn with_no_line_editor_a_prompt_has_a_start_and_no_end() {
    let Some(_same) = the_same_with_flux_and_without(NO_EDITOR, &["print one", ""]) else {
        return;
    };
    let Some(mut zsh) = Zsh::start(&How {
        files: &[(".zshrc", &format!("{PLAIN}unsetopt zle\n"))],
        ..HOW
    }) else {
        return;
    };
    zsh.send("false\rexit\r");
    zsh.until_ended();
    assert_eq!(zsh.told_since(1), ["A", "C false", "D 1", "A", "C exit"]);
}

// By an alarm of theirs, as a clock in a prompt is, and by a widget.
#[test]
fn a_prompt_drawn_again_sends_no_mark_and_the_next_command_is_whole() {
    let zshrc = "unset HISTFILE
setopt prompt_subst
PS1='$drawn> '
drawn=0
TMOUT=1
TRAPALRM() { (( ++drawn )); zle reset-prompt; print $drawn >> $HOME/log }
again() { drawn=again; zle reset-prompt; print again >> $HOME/log }
zle -N again
bindkey '^T' again
";
    let Some(mut zsh) = Zsh::at_a_prompt(zshrc) else {
        return;
    };
    let count = zsh.moments.len();
    let logs = |of: &mut Zsh, line: &str| {
        of.until(line, |it| {
            it.read_home("log").lines().any(|one| one == line)
        });
    };
    logs(&mut zsh, "1");
    zsh.send("\x14");
    logs(&mut zsh, "again");
    assert_eq!(zsh.told_since(count), NONE);
    assert!(zsh.rows().iter().all(String::is_empty), "{zsh}");
    zsh.run("TMOUT=0; false");
    assert_eq!(zsh.told_since(count), ["C TMOUT=0; false", "D 1", "A", "B"]);
}
