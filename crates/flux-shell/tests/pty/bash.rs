// A real bash with Flux's script: the marks zsh sends, and a line taken
// and handed back by Flux's two keys. Each test is run in every bash the
// machine has, a Mac's 3.2 and a newer one, and is skipped with none.

use std::time::Duration;

use std::fs;
use std::path::Path;

use flux_blocks::{Block, CommandLine, End, Run};
use flux_history::{Begins, Entry, of_bash};
use flux_marks::ShellMark;
use flux_shell::{WrittenBy, history_file};
use flux_terminal::Prompt;
use flux_testpty::{Bash, bashes};

use crate::running::{HOW, How, Shell, is_end};

// A `.bashrc` for a test that turns on none of its own.
const PLAIN: &str = "unset HISTFILE\nPS1='theirs> '\n";
// Since this one a function a key calls is handed bash's line.
const HANDS_ITS_LINE: u32 = 4;
// And since this one bash has a clock finer than a second.
const HAS_A_FINE_CLOCK: u32 = 5;

// Each bash here, marked, with this `.bashrc`, at its first prompt.
fn each(bashrc: &str, test: impl Fn(Shell, &Bash)) {
    each_started(&[(".bashrc", bashrc)], false, test);
}

fn each_started(files: &[(&str, &str)], login: bool, test: impl Fn(Shell, &Bash)) {
    for bash in bashes() {
        let program = bash.program.to_str().expect("a path that is text");
        let Some(mut shell) = Shell::start(&How {
            program,
            login,
            asks_for_pastes: false,
            files,
            ..HOW
        }) else {
            return;
        };
        shell.until_prompts(1);
        test(shell, &bash);
    }
}

#[test]
fn a_bash_says_its_folder_its_names_and_its_prompt_and_each_command() {
    each(PLAIN, |mut bash, which| {
        let folder = format!("F {}", bash.home().display());
        assert_eq!(bash.told(), [folder.as_str(), "A", "B"], "{which:?}");
        let names = bash.names.first().expect("its names, said once");
        let names = String::from_utf8_lossy(names.0.as_bytes()).into_owned();
        for name in ["ls", "echo", "cd", "if", "["] {
            assert!(names.split(' ').any(|said| said == name), "{name}");
        }
        assert!(!names.split(' ').any(|said| said.starts_with("__flux")));

        bash.run("echo hi; false");
        assert_eq!(bash.told_since(3), ["C echo hi; false", "D 1", "A", "B"]);
        bash.run("cd /");
        assert_eq!(bash.told_since(7), ["C cd /", "D 0", "F /", "A", "B"]);
        assert_eq!(bash.names.len(), 1, "said again only where one is new");
        bash.run("hello() { :; }");
        assert_eq!(bash.names.len(), 2, "{which:?}");
    });
}

#[test]
fn how_long_a_command_ran_is_said_as_finely_as_the_bash_has_a_clock() {
    each(PLAIN, |mut bash, which| {
        bash.run("sleep 1.2");
        let ShellMark::CommandEnd { ran_for, .. } = bash.last(is_end).mark else {
            panic!("no end");
        };
        let ran_for = ran_for.expect("a time");
        if which.version >= HAS_A_FINE_CLOCK {
            assert!(ran_for >= Duration::from_millis(1200), "{ran_for:?}");
            assert!(ran_for < Duration::from_millis(1900), "{ran_for:?}");
        } else {
            assert_eq!(ran_for.subsec_millis(), 0, "{ran_for:?}");
            assert!((1..=2).contains(&ran_for.as_secs()), "{ran_for:?}");
        }
    });
}

#[test]
fn a_prompt_drawn_again_sends_nothing_and_enter_on_an_empty_line_a_prompt_alone() {
    each(PLAIN, |mut bash, which| {
        bash.send("\x0c");
        bash.more_comes();
        assert_eq!(bash.told().len(), 3, "{which:?}: {:?}", bash.told());
        bash.send("\r");
        bash.until_prompts(2);
        assert_eq!(bash.told_since(3), ["A", "B"], "{which:?}");
        bash.interrupt();
        bash.until_prompts(3);
        assert_eq!(bash.told_since(5), ["A", "B"], "{which:?}");
    });
}

#[test]
fn the_nonce_is_out_of_the_environment_and_their_prompt_is_theirs_for_a_command() {
    each(PLAIN, |mut bash, which| {
        assert!(
            !bash.rows().iter().any(|row| row.contains("theirs>")),
            "{which:?}: {:?}",
            bash.rows()
        );
        bash.run("env | grep -c FLUX; echo \"[$PS1]\"");
        let rows = bash.rows();
        assert!(rows.iter().any(|row| row == "0"), "{which:?}: {rows:?}");
        assert!(rows.iter().any(|row| row == "[theirs> ]"), "{rows:?}");
    });
}

#[test]
fn a_line_submitted_is_run_over_what_lay_there_with_the_last_code_and_word_as_they_were() {
    each(PLAIN, |mut bash, which| {
        bash.run("false lastword");
        bash.send("typed before");
        bash.until_shown("typed before");
        bash.submit("echo code=$? word=$_");
        bash.until_shown("code=1 word=lastword");
        assert_eq!(
            bash.told_since(7),
            ["C echo code=$? word=$_", "D 0", "A", "B"],
            "{which:?}"
        );
    });
}

#[test]
fn any_byte_of_a_line_submitted_is_run_as_it_was_sent() {
    each(PLAIN, |mut bash, which| {
        let line = "printf '%s|' \"a\tb\" 'q;%' caf\u{e9} \u{1f600} \\\\ \u{1}x";
        bash.submit(line);
        bash.until_shown("|q;%|caf\u{e9}|");
        let rows = bash.rows();
        let printed = rows
            .iter()
            .find(|row| row.starts_with('a') && row.contains("|q;%|"))
            .unwrap_or_else(|| panic!("{which:?}: {rows:?}"));
        for part in ["|caf\u{e9}|", "\u{1f600}", "|\\|"] {
            assert!(printed.contains(part), "{which:?}: {part} in {printed}");
        }
        assert_eq!(bash.told_since(3)[0], format!("C {line}"), "{which:?}");
    });
}

// A bash since 4 hands a function its line, so what was typed ahead is
// handed back and a submit that names the ask runs it in front. An
// older one cannot: there it is erased, and said to have been nothing.
#[test]
fn what_lay_on_the_line_is_handed_back_where_the_bash_can_and_erased_where_it_cannot() {
    each(PLAIN, |mut bash, which| {
        bash.send("echo abc");
        bash.until_shown("echo abc");
        bash.ask(1);
        let hands = which.version >= HANDS_ITS_LINE;
        let handed = if hands {
            "R 1 line echo abc"
        } else {
            "R 1 line "
        };
        assert_eq!(bash.told_since(3), [handed], "{which:?}");
        bash.until("an empty line", |bash| {
            !bash.rows().iter().any(|row| row.contains("echo abc"))
        });

        let line = bash.keys.submit(2, b"echo def", Some(1));
        bash.send(line);
        bash.until_prompts(2);
        let ran = if hands {
            "C echo abcecho def"
        } else {
            "C echo def"
        };
        assert_eq!(
            bash.told_since(4),
            ["R 2 taken", ran, "D 0", "A", "B"],
            "{which:?}"
        );
    });
}

// The end of what Flux sent was lost on the way: nothing of it is run or
// typed in, and the key after it is taken as any.
#[test]
fn what_came_cut_short_is_said_to_be_cut_and_the_next_key_is_taken() {
    each(PLAIN, |mut bash, which| {
        let mut cut = bash.keys.submit(7, b"echo never", None);
        cut.truncate(cut.len() - b"\x1b[201~".len());
        bash.send(cut);
        bash.until("a reply", |bash| bash.told().len() == 4);
        let reply = &bash.told()[3];
        // Since 4 a read that waited too long hands on what it had.
        let said = if which.version >= HANDS_ITS_LINE {
            "R 7 cut"
        } else {
            "R ? cut"
        };
        assert_eq!(reply, said, "{which:?}");

        let mut both = bash.keys.submit(8, b"echo lost", None);
        both.truncate(both.len() - b"\x1b[201~".len());
        both.extend(bash.keys.submit(9, b"echo found", None));
        bash.send(both);
        bash.until_prompts(2);
        assert_eq!(
            bash.told_since(4),
            ["R 8 cut", "R 9 taken", "C echo found", "D 0", "A", "B"],
            "{which:?}"
        );
        assert!(!bash.rows().iter().any(|row| row.contains("never")));
        assert!(!bash.rows().iter().any(|row| row.contains("lost")));
    });
}

// bash asks for the rest at its own second prompt, which says the line
// goes on: there neither key is taken, and the person ends it on bash's
// own line.
#[test]
fn a_line_that_is_not_whole_goes_on_at_bashs_own_line_where_no_key_is_taken() {
    each(PLAIN, |mut bash, which| {
        let line = bash.keys.submit(4, b"echo \"open", None);
        bash.send(line);
        bash.until("the line goes on", |bash| {
            bash.told().last().is_some_and(|told| told == "S")
        });
        assert_eq!(bash.told_since(3), ["R 4 taken", "S"], "{which:?}");
        bash.ask(5);
        let asked = bash.told();
        assert!(
            asked.iter().any(|told| told == "R 5 not at a prompt"),
            "{which:?}: {asked:?}"
        );
        bash.send("closed\"\r");
        bash.until_prompts(2);
        bash.until_shown("closed");
        let after: Vec<String> = bash
            .told_since(5)
            .into_iter()
            .filter(|told| told != "S" && !told.starts_with('R'))
            .collect();
        assert_eq!(
            after,
            ["C echo \"open\nclosed\"", "D 0", "A", "B"],
            "{which:?}"
        );
    });
}

// A program that reads a line with bash's editor has the same keys. The
// line there is the person's answer: it is left alone.
#[test]
fn inside_a_read_the_line_is_left_alone_and_flux_is_told_it_is_no_prompt() {
    each(PLAIN, |mut bash, which| {
        bash.send("read -e -p 'q> ' answer; echo got $answer\r");
        bash.until_shown("q>");
        bash.send("mine");
        bash.until_shown("q> mine");
        bash.ask(9);
        let line = bash.keys.submit(10, b"echo not-run", None);
        bash.send(line);
        bash.until_replied(10);
        bash.send("\r");
        bash.until_prompts(2);
        bash.until_shown("got mine");
        let told = bash.told_since(4);
        assert_eq!(
            told,
            [
                "R 9 not at a prompt",
                "R 10 not at a prompt",
                "D 0",
                "A",
                "B"
            ],
            "{which:?}"
        );
        assert!(!bash.rows().iter().any(|row| row.contains("not-run")));
    });
}

// Their trap keeps `$_`, as one that is to leave it alone must.
const THEIR_HOOKS: &str = "unset HISTFILE\nPS1='theirs> '\ncalls=0\n\
     counted() { calls=$((calls+1)); : \"$1\"; }\ntrap 'counted \"$_\"' DEBUG\n\
     PROMPT_COMMAND='echo \"pc=$? word=$_\"'\n";

// Theirs run as they would with no Flux: the trap before each command,
// and PROMPT_COMMAND with the code and the last word the command left.
#[test]
fn their_own_prompt_command_and_debug_trap_run_beside_fluxs() {
    each(THEIR_HOOKS, |mut bash, which| {
        bash.run("false lastword");
        bash.until_shown("pc=1 word=lastword");
        assert_eq!(bash.told_since(3), ["C false lastword", "D 1", "A", "B"]);
        bash.run("echo calls=$((calls > 3))");
        bash.until_shown("calls=1");
        bash.run("trap -p DEBUG");
        bash.until_shown("counted \"$_\"");
        assert!(
            bash.rows().iter().any(|row| row.contains("__flux_debug")),
            "{which:?}"
        );
    });
}

// A line of theirs sets each anew, with Flux's gone from it. The trap
// is put right at the very next prompt. PROMPT_COMMAND is put right by
// the trap before the next command, so one prompt has no marks.
#[test]
fn hooks_a_line_of_theirs_sets_anew_are_put_right() {
    each(PLAIN, |mut bash, which| {
        bash.run("trap 'mine=1' DEBUG");
        assert_eq!(
            bash.told_since(3),
            ["C trap 'mine=1' DEBUG", "D 0", "A", "B"],
            "{which:?}"
        );
        bash.run("echo mine=$mine");
        bash.until_shown("mine=1");
        assert_eq!(
            bash.told_since(7),
            ["C echo mine=$mine", "D 0", "A", "B"],
            "{which:?}"
        );

        bash.send("PROMPT_COMMAND='echo only-mine'\r");
        bash.until_shown("only-mine");
        bash.more_comes();
        assert_eq!(bash.told_since(11), ["C PROMPT_COMMAND='echo only-mine'"]);
        bash.send("true\r");
        bash.until_prompts(4);
        bash.run("echo again");
        let told = bash.told();
        assert_eq!(
            told[told.len() - 4..],
            ["C echo again", "D 0", "A", "B"],
            "{which:?}"
        );
        assert!(bash.rows().iter().filter(|row| *row == "only-mine").count() >= 3);
    });
}

// A list where bash runs one, since 5.1, and the same two as one line
// where it would run the first alone.
const THEIR_LIST: &str = "unset HISTFILE\nPS1='theirs> '\n\
     if ((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)); then\n\
     PROMPT_COMMAND=('echo one=$?' 'echo two')\nelse\n\
     PROMPT_COMMAND='echo one=$?; echo two'\nfi\n";

#[test]
fn a_prompt_command_that_is_a_list_is_run_whole_between_fluxs_two() {
    each(THEIR_LIST, |mut bash, which| {
        bash.run("false");
        bash.until_shown("one=1");
        bash.until_shown("two");
        assert_eq!(
            bash.told_since(3),
            ["C false", "D 1", "A", "B"],
            "{which:?}"
        );
        // One more, as a tool's line read by hand adds its own: it is
        // after Flux's last until the next prompt, and what it runs is
        // no command of the person's. A bash that runs no list runs the
        // first of one, which Flux's two are in all the same.
        bash.run("PROMPT_COMMAND+=('echo three')");
        bash.run("true");
        bash.run("echo done");
        let told = bash.told();
        assert_eq!(
            told[told.len() - 12..],
            [
                "C PROMPT_COMMAND+=('echo three')",
                "D 0",
                "A",
                "B",
                "C true",
                "D 0",
                "A",
                "B",
                "C echo done",
                "D 0",
                "A",
                "B"
            ],
            "{which:?}"
        );
        let shown = |what: &str| {
            bash.rows()
                .iter()
                .filter(|row| row.starts_with(what))
                .count()
        };
        assert_eq!(shown("one="), shown("two"), "{which:?}: {:?}", bash.rows());
    });
}

const PROFILE: &str = "unset HISTFILE\nPS1='theirs> '\nfrom=profile\n";
const BASHRC: &str = "unset HISTFILE\nPS1='theirs> '\nfrom=bashrc\n";

// A login bash reads no file it is started with. Flux's file reads what
// one reads, whichever way the bash could be started.
#[test]
fn a_login_bash_reads_the_first_login_file_there_is_and_any_other_its_bashrc() {
    let files = [(".bash_profile", PROFILE), (".bashrc", BASHRC)];
    each_started(&files, true, |mut bash, which| {
        bash.run("echo from=$from");
        bash.until_shown("from=profile");
        assert_eq!(bash.told_since(3)[0], "C echo from=$from", "{which:?}");
    });
    each_started(
        &[(".profile", PROFILE), (".bashrc", BASHRC)],
        true,
        |mut bash, _| {
            bash.run("echo from=$from");
            bash.until_shown("from=profile");
        },
    );
    each_started(&files, false, |mut bash, _| {
        bash.run("echo from=$from");
        bash.until_shown("from=bashrc");
    });
}

// Since this one a bash is started as a true login shell with Flux's
// file. An older one is started as none, and the file reads the rest.
const IS_A_TRUE_LOGIN_SHELL: u32 = 4;
const SAYS_GOODBYE: &str = "echo bye > \"$HOME/logged-out\"\n";
const WAS_READ: &str = "echo read > \"$HOME/bash-env-was-read\"\n";

// What the way bash is started could leave behind, and does not: the
// mode it is started in, that mode's history file, Flux's file in `ENV`
// where an `sh` of theirs would read it, and a word of Flux's in the
// environment. Their own `ENV` is theirs still. The bash that starts
// the shell reads no `BASH_ENV` of theirs, as no terminal's would.
#[test]
fn a_login_bash_is_a_true_one_since_4_and_nothing_of_how_it_was_started_is_left() {
    let files = [
        (".bash_profile", "PS1='theirs> '\n"),
        (".bash_logout", SAYS_GOODBYE),
        ("bash-env", WAS_READ),
    ];
    for which in bashes() {
        let program = which.program.to_str().expect("a path that is text");
        let Some(mut bash) = Shell::start(&How {
            program,
            login: true,
            asks_for_pastes: false,
            files: &files,
            set: &[("ENV", "/their/env"), ("BASH_ENV", "$HOME/bash-env")],
            ..HOW
        }) else {
            return;
        };
        bash.until_prompts(1);
        bash.run("shopt -q login_shell; echo login=$? zero=$0");
        bash.run("shopt -qo posix; echo posix=$? ${POSIXLY_CORRECT-none} ${HISTFILE#$HOME/}");
        bash.run("echo env=$ENV; env | grep -c -e '^ENV=' -e FLUX_");
        let rows = bash.rows();
        let shown = |wanted: &str| rows.iter().any(|row| row == wanted);
        assert!(shown("posix=1 none .bash_history"), "{which:?}: {rows:?}");
        assert!(shown("env=/their/env") && shown("1"), "{which:?}: {rows:?}");
        let is_one = which.version >= IS_A_TRUE_LOGIN_SHELL;
        let says = if is_one {
            "login=0 zero=-bash".to_owned()
        } else {
            format!("login=1 zero={program}")
        };
        assert!(shown(&says), "{which:?}: {rows:?}");
        assert!(!bash.home().join("bash-env-was-read").exists(), "{which:?}");

        bash.send("exit\r");
        bash.until_ended();
        let said_goodbye = bash.home().join("logged-out").exists();
        assert_eq!(said_goodbye, is_one, "{which:?}");
    }
}

// Each option of bash's as a login bash has it that is started with
// nothing of Flux's: the mode Flux starts one in is among them.
#[test]
fn a_login_bash_has_each_option_as_one_started_with_no_marks_has_it() {
    let files = [(".bash_profile", "PS1='theirs> '\n")];
    for which in bashes() {
        let program = which.program.to_str().expect("a path that is text");
        let options = |marked: bool| {
            let mut bash = Shell::start(&How {
                program,
                login: true,
                asks_for_pastes: false,
                files: &files,
                marked,
                ..HOW
            })?;
            if marked {
                bash.until_prompts(1);
            } else {
                bash.until_shown("theirs>");
            }
            bash.send("{ shopt -p; set -o; } > ~/options; echo wrote-$((40 + 2))\r");
            bash.until_shown("wrote-42");
            Some(bash.read_home("options"))
        };
        let (Some(marked), Some(plain)) = (options(true), options(false)) else {
            return;
        };
        assert!(plain.contains("posix"), "{which:?}: {plain}");
        // An older bash is started as no login shell, and says so.
        let but_login = |all: String| {
            let rows = all.lines().filter(|row| !row.ends_with("login_shell"));
            rows.collect::<Vec<&str>>().join("\n")
        };
        if which.version >= IS_A_TRUE_LOGIN_SHELL {
            assert_eq!(marked, plain, "{which:?}");
        } else {
            assert_eq!(but_login(marked), but_login(plain), "{which:?}");
        }
    }
}

// vi's keys: a line is submitted with the editor in its command mode, and
// the next begins in insert mode as any does.
#[test]
fn a_line_is_taken_with_vis_keys_in_either_of_its_modes() {
    each(
        "unset HISTFILE\nPS1='theirs> '\nset -o vi\n",
        |mut bash, which| {
            bash.send("typed\x1b");
            bash.until_shown("typed");
            bash.submit("echo first");
            bash.until_shown("first");
            bash.submit("echo second");
            assert_eq!(
                bash.told_since(3),
                [
                    "C echo first",
                    "D 0",
                    "A",
                    "B",
                    "C echo second",
                    "D 0",
                    "A",
                    "B"
                ],
                "{which:?}"
            );
        },
    );
}

// bash puts an alias in as it reads a function: Flux's are read with
// none in force, so a name of theirs for something else changes nothing.
#[test]
fn an_alias_of_theirs_by_a_name_the_script_uses_changes_nothing() {
    let aliased = "unset HISTFILE\nPS1='theirs> '\n\
         alias printf=false builtin=false read=false bind=false local=false trap=false\n";
    each(aliased, |mut bash, which| {
        bash.submit("echo fine");
        bash.until_shown("fine");
        assert_eq!(
            bash.told_since(3),
            ["C echo fine", "D 0", "A", "B"],
            "{which:?}"
        );
        bash.run("alias | grep -c printf");
        assert!(bash.rows().iter().any(|row| row == "1"), "{which:?}");
    });
}

// A line bash keeps out of its history is known only where Flux sent it.
#[test]
fn a_line_kept_out_of_the_history_is_said_where_flux_submitted_it() {
    let kept_out = "unset HISTFILE\nPS1='theirs> '\nHISTCONTROL=ignorespace\n";
    each(kept_out, |mut bash, which| {
        bash.submit(" echo sent");
        assert_eq!(bash.told_since(3)[0], "C  echo sent", "{which:?}");
        bash.run(" echo typed");
        assert_eq!(bash.told_since(7)[0], "C not said", "{which:?}");
        bash.run("echo kept");
        assert_eq!(bash.told_since(11)[0], "C echo kept", "{which:?}");
        // A line bash calls no trap for began no command, and is not
        // the line of the next one, which is not there.
        bash.run("defined() { :; }");
        assert_eq!(bash.told_since(15), ["A", "B"], "{which:?}");
        bash.run(" defined");
        assert_eq!(bash.told_since(17)[0], "C not said", "{which:?}");
    });
}

// One of several rows is one command where bash is handed its line, and
// a command a row where it is typed in.
#[test]
fn a_line_of_two_rows_is_one_command_or_one_a_row_in_an_old_bash() {
    each(PLAIN, |mut bash, which| {
        let line = bash.keys.submit(1, b"echo one\necho two", None);
        bash.send(line);
        bash.until_shown("two");
        if which.version >= HANDS_ITS_LINE {
            bash.until_prompts(2);
            assert_eq!(
                bash.told_since(3),
                ["R 1 taken", "C echo one\necho two", "D 0", "A", "B"],
                "{which:?}"
            );
        } else {
            bash.until_prompts(3);
            assert_eq!(
                bash.told_since(3),
                [
                    "R 1 taken",
                    "C echo one",
                    "D 0",
                    "A",
                    "B",
                    "C echo two",
                    "D 0",
                    "A",
                    "B"
                ],
                "{which:?}"
            );
        }
    });
}

// A function of theirs on a key is no command. A bash older than 4 does
// not say what it is, and there it is taken for one.
#[test]
fn a_function_of_theirs_on_a_key_is_no_command_where_bash_says_what_it_is() {
    let bound =
        "unset HISTFILE\nPS1='theirs> '\nmine() { pressed=1; }\nbind -x '\"\\C-o\": mine'\n";
    each(bound, |mut bash, which| {
        if which.version < HANDS_ITS_LINE {
            return;
        }
        bash.send("\x0f");
        bash.more_comes();
        bash.run("echo pressed=$pressed");
        bash.until_shown("pressed=1");
        assert_eq!(
            bash.told_since(3),
            ["C echo pressed=$pressed", "D 0", "A", "B"],
            "{which:?}"
        );
    });
}

fn printed(block: &Block<'_>) -> Vec<String> {
    block.lines().map(|line| line.text().to_owned()).collect()
}

// What a pane's terminal makes of it: as of zsh, in `blocks.rs`.
#[test]
fn three_commands_are_three_blocks_each_with_what_it_printed_and_how_it_ended() {
    each(PLAIN, |mut bash, which| {
        let typed = [
            "echo hello",
            "printf part; false",
            "for i in $(seq 100); do echo row $i; done",
        ];
        for line in typed {
            bash.submit(line);
        }
        assert_eq!(bash.pane.prompt(), Prompt::Open, "{which:?}");

        let blocks: Vec<Block<'_>> = bash.pane.blocks().collect();
        let ran: Vec<&Block<'_>> = blocks
            .iter()
            .filter(|block| block.command().is_some())
            .collect();
        let mut codes: Vec<i32> = Vec::new();
        for (block, line) in ran.iter().zip(typed) {
            let command = block.command().expect("a command's");
            let said = matches!(command.line(), CommandLine::Said(said) if said.as_bytes() == line.as_bytes());
            assert!(said, "{which:?}: {line}");
            let Run::Ended(End::Known { exit_code, ran_for }) = command.run() else {
                panic!("{line} has not ended as it should: {command:?}");
            };
            assert!(ran_for.is_some(), "bash times {line}");
            codes.push(exit_code);
        }
        assert_eq!(codes, [0_i32, 1_i32, 0_i32], "{which:?}");
        let printed: Vec<Vec<String>> = ran.into_iter().map(printed).collect();
        assert_eq!(printed[0], ["hello"], "{which:?}");
        assert_eq!(printed[1], ["part"], "{which:?}");
        assert_eq!(printed[2].len(), 100, "{which:?}");
        assert_eq!(printed[2][99], "row 100", "{which:?}");
    });
}

// The same where it is one line of commands, on every bash.
#[test]
fn what_they_add_after_fluxs_last_is_no_command_and_is_before_it_from_the_next_prompt() {
    let theirs = "unset HISTFILE\nPS1='theirs> '\nPROMPT_COMMAND='echo one'\n";
    each(theirs, |mut bash, which| {
        bash.run("PROMPT_COMMAND=\"$PROMPT_COMMAND; echo added\"");
        bash.run("true");
        bash.until_shown("added");
        let told = bash.told_since(3);
        assert_eq!(
            told,
            [
                "C PROMPT_COMMAND=\"$PROMPT_COMMAND; echo added\"",
                "D 0",
                "A",
                "B",
                "C true",
                "D 0",
                "A",
                "B"
            ],
            "{which:?}"
        );
        let line = bash.keys.submit(1, b"echo sent", None);
        bash.send(line);
        bash.until_shown("sent");
        bash.until_prompts(4);
        assert_eq!(
            bash.told_since(11)[..2],
            ["R 1 taken", "C echo sent"],
            "{which:?}"
        );
    });
}

// Each variable of Flux's is read with a word for where it is not set.
#[test]
fn a_shell_that_takes_an_unset_variable_for_an_error_has_none_of_fluxs() {
    each(
        "unset HISTFILE\nPS1='theirs> '\nset -u\n",
        |mut bash, which| {
            bash.run("echo typed");
            bash.submit("echo sent");
            bash.send("echo ahead");
            bash.until_shown("echo ahead");
            bash.ask(1);
            bash.until_replied(1);
            let line = bash.keys.submit(2, b"echo \"open", Some(1));
            bash.send(line);
            bash.until_replied(2);
            bash.send("closed\"\r");
            bash.until_shown("closed");
            bash.run("cd /");
            let wrong: Vec<String> = bash
                .rows()
                .into_iter()
                .filter(|row| row.contains("unbound") || row.contains("__flux"))
                .collect();
            assert!(wrong.is_empty(), "{which:?}: {wrong:?}");
        },
    );
}

// The whole way: the file a real bash wrote as it ended is where Flux
// looks for one, and its commands are read back with their times. A
// login bash since 4 is started in a mode that keeps another file, which
// Flux's startup file puts right.
#[test]
fn what_a_bash_wrote_in_its_own_history_is_found_and_read_back() {
    let keeps_times = "PS1='theirs> '\nHISTTIMEFORMAT='%s '\n";
    let files = [(".bashrc", keeps_times), (".bash_profile", keeps_times)];
    for login in [false, true] {
        each_started(&files, login, |mut bash, which| {
            bash.run("echo kept");
            bash.submit("echo sent by the box");
            bash.send("exit\r");
            bash.until_ended();

            let found = history_file(&which.program, Some(&bash.home()), |_| None);
            let found = found.expect("bash has one");
            assert_eq!(found.written_by, WrittenBy::Bash);
            let bytes = fs::read(&found.path).expect("the file bash wrote");
            let read = of_bash(&bytes, Begins::AtTheStart);
            let ran: Vec<&str> = read.iter().map(Entry::command).collect();
            let wanted = ["echo kept", "echo sent by the box", "exit"];
            assert_eq!(ran, wanted, "{which:?}, login: {login}");
            assert!(read.iter().all(|entry| entry.at().is_some()), "{which:?}");
            let others: &Path = &bash.home().join(".sh_history");
            assert!(!others.exists(), "{which:?}, login: {login}");
        });
    }
}

// The tests start each shell with no `SHELL` but the launch's own, as
// Flux does where its own names another: the shell the account had at
// its login.
#[test]
fn a_program_in_the_pane_is_told_the_shell_that_was_started_there() {
    for login in [false, true] {
        each_started(&[], login, |mut bash, which| {
            bash.run("echo \"its shell is <$SHELL>\"");
            let program = which.program.display();
            bash.until_shown(&format!("its shell is <{program}>"));
        });
    }
}
