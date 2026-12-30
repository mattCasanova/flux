// A real fish, where the machine has one, with Flux's script: the marks
// zsh sends, and a line taken and handed back by fish's own two keys.

use std::time::Duration;

use std::fs;

use flux_blocks::{Block, CommandLine, End, Run};
use flux_history::{Begins, Entry, of_fish};
use flux_marks::ShellMark;
use flux_shell::{WrittenBy, history_file};
use flux_terminal::Prompt;

use crate::running::{HOW, How, Shell, is_end};

const CONFIG: &str = ".config/fish/config.fish";
// A config for a test that turns on nothing of its own: no greeting.
const QUIET: &str = "set -g fish_greeting\n";
// A marked fish with this config, at its first prompt.
fn at_a_prompt(config: &str) -> Option<Shell> {
    started(config, false)
}

// None where the machine has no fish Flux's script sends marks in, or no
// PTY opens: the test has said SKIPPED.
fn started(config: &str, login: bool) -> Option<Shell> {
    let program = flux_testpty::fish()?;
    let mut fish = Shell::start(&How {
        program: program.to_str()?,
        login,
        files: &[(CONFIG, config)],
        ..HOW
    })?;
    fish.until_prompts(1);
    Some(fish)
}

#[test]
fn a_fish_says_its_folder_its_names_and_its_prompt_and_each_command() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    let folder = format!("F {}", fish.home().display());
    assert_eq!(fish.told(), [folder.as_str(), "A", "B"]);
    let names = fish.names.first().expect("its names, said once");
    let names = String::from_utf8_lossy(names.0.as_bytes()).into_owned();
    for name in ["ls", "echo", "cd", "if"] {
        assert!(names.split(' ').any(|said| said == name), "{name}");
    }

    fish.run("echo hi; false");
    assert_eq!(fish.told_since(3), ["C echo hi; false", "D 1", "A", "B"]);
    fish.run("cd /");
    assert_eq!(fish.told_since(7), ["C cd /", "D 0", "F /", "A", "B"]);
    assert_eq!(fish.names.len(), 1, "said again only where one is new");
}

#[test]
fn how_long_a_command_ran_is_said_to_the_millisecond() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.run("sleep 0.3");
    let ShellMark::CommandEnd { ran_for, .. } = fish.last(is_end).mark else {
        panic!("an end");
    };
    let ran_for = ran_for.expect("fish has a clock");
    assert!(
        ran_for >= Duration::from_millis(300) && ran_for < Duration::from_secs(5),
        "{ran_for:?}"
    );
    assert_ne!(ran_for.subsec_millis(), 0, "not whole seconds: {ran_for:?}");
}

// As zsh: a prompt drawn again is no new prompt, and an Enter on an
// empty line is one.
#[test]
fn a_prompt_drawn_again_sends_nothing_and_an_empty_line_sends_a_new_prompt() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.send("\x0c");
    fish.more_comes();
    fish.run("");
    assert_eq!(fish.told_since(3), ["A", "B"]);
}

#[test]
fn the_nonce_is_out_of_the_environment_and_fish_draws_no_prompt_of_its_own() {
    let Some(mut fish) =
        at_a_prompt("set -g fish_greeting\nfunction fish_prompt; echo 'theirs> '; end\n")
    else {
        return;
    };
    fish.run("echo in''side (env | string match -r '^FLUX' | count)");
    fish.until_shown("inside 0");
    assert!(
        fish.rows().iter().all(|row| !row.contains("theirs")),
        "{fish}"
    );
    let prompt = fish.last(|mark| *mark == ShellMark::PromptEnd);
    assert_eq!(
        prompt.up_to_the_cursor(),
        "",
        "typing starts where the prompt does"
    );
}

#[test]
fn a_line_submitted_runs_whatever_lay_there_and_is_said_to_be_taken_first() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.send("typed before");
    fish.until_shown("typed before");
    fish.submit("echo one\necho 't%w;o \\\\ caf\u{e9}'");
    assert_eq!(
        fish.told_since(3),
        ["C echo one\necho 't%w;o \\\\ caf\u{e9}'", "D 0", "A", "B"]
    );
    fish.until_shown("t%w");
    let shown = fish.rows();
    assert!(shown.iter().any(|row| row.trim_end() == "one"), "{fish}");
    assert!(
        shown
            .iter()
            .any(|row| row.trim_end() == "t%w;o \\ caf\u{e9}"),
        "{fish}"
    );
    // An empty line is a new prompt, as an Enter there is.
    fish.submit("");
    assert_eq!(fish.told_since(7), ["A", "B"]);
}

// With vi's keys a line begins in another mode than with emacs', and
// fish takes every binding away when the keys are changed.
#[test]
fn a_line_is_taken_with_vis_keys_too() {
    let Some(mut fish) = at_a_prompt("set -g fish_greeting\nfish_vi_key_bindings\n") else {
        return;
    };
    fish.submit("echo insert");
    fish.send("\x1b");
    fish.more_comes();
    fish.submit("echo normal");
    assert_eq!(
        fish.told_since(3),
        [
            "C echo insert",
            "D 0",
            "A",
            "B",
            "C echo normal",
            "D 0",
            "A",
            "B"
        ]
    );
}

// fish runs no line that does not parse, and from a function would
// tell of it with Flux's own names: so it is left on fish's line, for
// the person to end there.
#[test]
fn a_line_that_does_not_parse_or_is_not_whole_is_left_on_fishs_line() {
    for line in ["echo )", "begin"] {
        let Some(mut fish) = at_a_prompt(QUIET) else {
            return;
        };
        fish.send(fish.keys.submit(4, line.as_bytes(), None));
        fish.until("its line goes on", |fish| {
            fish.told().last().is_some_and(|last| last == "S")
        });
        assert_eq!(fish.told_since(3), ["R 4 taken", "S"], "{line}");
        fish.until_shown(line);
        assert!(
            fish.rows().iter().all(|row| !row.contains("__flux")),
            "{fish}"
        );
        fish.ask(5);
        assert_eq!(fish.told_since(5), [format!("R 5 line {line}")]);
    }
}

#[test]
fn what_lies_on_the_line_is_handed_back_and_gone_and_a_line_that_names_the_ask_runs_after_it() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.ask(1);
    assert_eq!(fish.told_since(3), ["R 1 line "]);
    fish.send("echo caf\u{e9} 'x;%'");
    fish.until_shown("x;%");
    fish.ask(2);
    assert_eq!(fish.told_since(4), ["R 2 line echo caf\u{e9} 'x;%'"]);
    fish.until("its row to be empty", |fish| {
        fish.rows().iter().all(|row| row.trim_end().is_empty())
    });
    // Not known to have come: it is handed back again, in front of
    // what was typed since.
    fish.send(" more");
    fish.until_shown("more");
    fish.send(fish.keys.hand_back(3, Some(2)));
    fish.until_replied(3);
    assert_eq!(fish.told_since(5), ["R 3 line echo caf\u{e9} 'x;%' more"]);
    let prompts = fish.prompts();
    fish.send(fish.keys.submit(4, b" last", Some(2)));
    fish.until_prompts(prompts + 1);
    assert_eq!(
        fish.told_since(6),
        [
            "R 4 taken",
            "C echo caf\u{e9} 'x;%' more last",
            "D 0",
            "A",
            "B"
        ]
    );
    // Let go once a line has run it.
    fish.ask(5);
    assert_eq!(fish.told_since(11), ["R 5 line "]);
}

#[test]
fn what_came_cut_is_said_to_be_and_nothing_is_done() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.send("typed");
    fish.until_shown("typed");
    let whole = fish.keys.submit(7, b"echo never", None);
    let cut = String::from_utf8(whole)
        .expect("printable")
        .replace("never;", "nev;");
    fish.send(cut);
    fish.until_replied(7);
    assert_eq!(fish.told_since(3), ["R 7 cut"]);
    assert!(
        fish.rows().iter().any(|row| row.starts_with("typed")),
        "{fish}"
    );
}

// The person's own paste is theirs: it is typed in as it came, and one
// that follows a line of Flux's is not taken for another.
#[test]
fn a_paste_of_the_persons_own_goes_to_the_line() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.submit("echo first");
    fish.paste("echo '7;;4'");
    fish.until_shown("echo '7;;4'");
    fish.run("");
    assert_eq!(
        fish.told_since(3),
        [
            "C echo first",
            "D 0",
            "A",
            "B",
            "C echo '7;;4'",
            "D 0",
            "A",
            "B"
        ]
    );
}

// fish's `read` has the same keys as its prompt. The line there is the
// person's answer to a program: neither key takes it, runs it or puts
// another in its place, and each is told this is no prompt. Flux sends
// none while a command runs, and `read` is one. The prompt after is as
// any other.
#[test]
fn inside_fishs_own_read_the_line_is_left_alone_and_flux_is_told_it_is_no_prompt() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    fish.send("read -P 'q> ' answer; echo got $answer\r");
    fish.until_shown("q>");
    fish.send("mine");
    fish.until_shown("q> mine");
    fish.ask(9);
    let line = fish.keys.submit(10, b"echo not-run", None);
    fish.send(line);
    fish.until_replied(10);
    let shown = fish.rows();
    assert!(
        shown.iter().any(|row| row.trim_end() == "q> mine"),
        "{shown:?}"
    );
    fish.send("\r");
    fish.until_prompts(2);
    fish.until_shown("got mine");
    fish.submit("echo ours");
    assert_eq!(
        fish.told_since(3),
        [
            "C read -P 'q> ' answer; echo got $answer",
            "R 9 not at a prompt",
            "R 10 not at a prompt",
            "D 0",
            "A",
            "B",
            "C echo ours",
            "D 0",
            "A",
            "B"
        ]
    );
    let after = fish.rows();
    assert!(
        !after.iter().any(|row| row.contains("not-run")),
        "{after:?}"
    );
}

fn printed(block: &Block<'_>) -> Vec<String> {
    block.lines().map(|line| line.text().to_owned()).collect()
}

// What a pane's terminal makes of it: as of zsh, in `blocks.rs`.
#[test]
fn three_commands_are_three_blocks_each_with_what_it_printed_and_how_it_ended() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    let typed = [
        "echo hello",
        "echo -n part; false",
        "for i in (seq 100); echo row $i; end",
    ];
    for line in typed {
        fish.submit(line);
    }
    assert_eq!(fish.pane.prompt(), Prompt::Open);

    let blocks: Vec<Block<'_>> = fish.pane.blocks().collect();
    let (between, ran): (Vec<&Block<'_>>, Vec<&Block<'_>>) =
        blocks.iter().partition(|block| block.command().is_none());
    let prompts: Vec<Vec<String>> = between.into_iter().map(printed).collect();
    let mut expected = typed.map(|line| vec![line.to_owned()]).to_vec();
    expected.push(Vec::new());
    assert_eq!(prompts, expected);

    let mut codes: Vec<i32> = Vec::new();
    for (block, line) in ran.iter().zip(typed) {
        let command = block.command().expect("a command's");
        let said =
            matches!(command.line(), CommandLine::Said(said) if said.as_bytes() == line.as_bytes());
        assert!(said, "{line}");
        let Run::Ended(End::Known { exit_code, ran_for }) = command.run() else {
            panic!("{line} has not ended as it should: {command:?}");
        };
        assert!(ran_for.is_some(), "fish times {line}");
        codes.push(exit_code);
    }
    assert_eq!(codes, [0_i32, 1_i32, 0_i32]);
    let printed: Vec<Vec<String>> = ran.into_iter().map(printed).collect();
    assert_eq!(printed[0], ["hello"]);
    assert_eq!(
        printed[1],
        ["part"],
        "and none of fish's sign for no end of line"
    );
    let rows: Vec<String> = (1_u8..=100).map(|number| format!("row {number}")).collect();
    assert_eq!(printed[2], rows, "more than a screen of them");
}

// fish 4.1 and later would ask their terminal three things at each
// prompt and wait for the answer, and a paste that came meanwhile was
// played back out of its place: the two of a line entered as the prompt
// opens were typed in as text, one run in three. Flux starts a fish
// that asks nothing, so nothing here is answered, and it never waits.
#[test]
fn a_marked_fish_asks_its_terminal_nothing_and_takes_a_line_as_the_prompt_opens() {
    let Some(mut fish) = at_a_prompt(QUIET) else {
        return;
    };
    for (number, said) in [(1_u32, "one"), (3, "two"), (5, "three")] {
        let line = format!("echo {said}");
        let mut both = fish.keys.hand_back(number, None);
        both.extend(fish.keys.submit(number + 1, line.as_bytes(), Some(number)));
        fish.send(both);
        fish.until_prompts(usize::try_from(number).expect("a small number") / 2 + 2);
    }
    assert_eq!(fish.answers, b"", "it asked its terminal something");
    let replies: Vec<String> = fish
        .told_since(0)
        .into_iter()
        .filter(|told| told.starts_with('R'))
        .collect();
    assert_eq!(
        replies,
        [
            "R 1 line ",
            "R 2 taken",
            "R 3 line ",
            "R 4 taken",
            "R 5 line ",
            "R 6 taken"
        ]
    );
}

// Started as a login shell, by its name with a `-` before it, it reads
// the command that loads the script all the same; and the person's own
// config has run by then, as it would with no Flux.
#[test]
fn a_login_fish_reads_the_persons_config_and_then_fluxs_script() {
    let Some(mut fish) = started("set -g fish_greeting\nset -g theirs ran\n", true) else {
        return;
    };
    fish.submit("status is-login; and echo login $theirs");
    fish.until_shown("login ran");
    assert_eq!(
        fish.told_since(3),
        ["C status is-login; and echo login $theirs", "D 0", "A", "B"]
    );
}

// The whole way: the file a real fish wrote is where Flux looks for one,
// and its commands are read back with their times.
#[test]
fn what_a_fish_wrote_in_its_own_history_is_found_and_read_back() {
    let (Some(mut fish), Some(program)) = (at_a_prompt(QUIET), flux_testpty::fish()) else {
        return;
    };
    fish.run("echo kept");
    fish.submit("echo sent by the box");
    fish.send("exit\r");
    fish.until_ended();

    let found = history_file(&program, Some(&fish.home()), |_| None);
    let found = found.expect("fish has one");
    assert_eq!(found.written_by, WrittenBy::Fish);
    let bytes = fs::read(&found.path).expect("the file fish wrote");
    let read = of_fish(&bytes, Begins::AtTheStart);
    let ran: Vec<&str> = read.iter().map(Entry::command).collect();
    assert_eq!(ran[..2], ["echo kept", "echo sent by the box"], "{ran:?}");
    assert!(read.iter().all(|entry| entry.at().is_some()));
}
