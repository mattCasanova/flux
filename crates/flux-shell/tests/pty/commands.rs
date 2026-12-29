use std::fs;
use std::time::Duration;

use flux_marks::{CommandLine, ShellMark};

use crate::running::{HOW, How, PLAIN, Zsh, is_end, is_start};

#[test]
fn a_shell_says_its_folder_and_then_its_prompt() {
    let Some(zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let home = fs::canonicalize(zsh.home()).expect("a home");
    let ShellMark::Folder(folder) = &zsh.moments[0].mark else {
        panic!("no folder first: {zsh}");
    };
    let said = String::from_utf8(folder.as_bytes().to_vec()).expect("a path");
    assert_eq!(fs::canonicalize(said).expect("a folder"), home);
    assert_eq!(zsh.told_since(1), ["A", "B"]);
}

#[test]
fn a_command_says_its_line_and_its_code_and_the_folder_is_not_said_again() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("true");
    zsh.run("(exit 7)");
    zsh.run("f() { return 1000 }; f");
    assert_eq!(
        zsh.told_since(count),
        [
            "C true",
            "D 0",
            "A",
            "B",
            "C (exit 7)",
            "D 7",
            "A",
            "B",
            "C f() { return 1000 }; f",
            "D 1000",
            "A",
            "B",
        ]
    );
}

#[test]
fn a_commands_run_time_is_how_long_it_ran() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (line, least) in [("sleep 0.3", 300), ("true", 0)] {
        zsh.run(line);
        let ShellMark::CommandEnd {
            ran_for: Some(ran_for),
            ..
        } = zsh.last(is_end).mark
        else {
            panic!("no time: {zsh}");
        };
        assert!(
            ran_for >= Duration::from_millis(least),
            "{line} {ran_for:?}"
        );
        assert!(ran_for < Duration::from_secs(20), "{line} {ran_for:?}");
    }
}

// As where `zsh/datetime` cannot be loaded.
#[test]
fn with_no_clock_a_command_ends_with_no_run_time() {
    let zshrc = format!("{PLAIN}zmodload -F zsh/datetime -p:EPOCHREALTIME\n");
    let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
        return;
    };
    zsh.run("false");
    assert_eq!(
        zsh.last(is_end).mark,
        ShellMark::CommandEnd {
            exit_code: 1_i32,
            ran_for: None
        }
    );
}

#[test]
fn a_new_folder_is_said_once_before_the_prompt_whatever_is_in_its_name() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let name = "a b;c%41\n\u{e9}\u{6f22}";
    fs::create_dir_all(zsh.home().join(name)).expect("a folder is made");
    let count = zsh.moments.len();
    zsh.run("cd a*");
    zsh.run("true");
    let told = zsh.told_since(count);
    assert_eq!(told[..2], ["C cd a*", "D 0"]);
    assert!(
        told[2].starts_with("F /") && told[2].ends_with(name),
        "{told:?}"
    );
    assert_eq!(told[3..], ["A", "B", "C true", "D 0", "A", "B"]);
}

#[test]
fn a_line_that_runs_nothing_starts_and_ends_no_command() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("false");
    let count = zsh.moments.len();
    zsh.run("");
    zsh.run("   ");
    zsh.run(")");
    zsh.send("half a line");
    zsh.until_shown("half a line");
    zsh.interrupt();
    assert_eq!(zsh.told_since(count), ["A", "B"].repeat(4));
}

#[test]
fn a_line_is_said_as_typed_with_what_history_put_in_it() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!(
        "{PLAIN}setopt hist_ignore_space\nalias hi='print hello'\n"
    )) else {
        return;
    };
    for (typed, said) in [
        ("hi there", "C hi there"),
        ("!!", "C hi there"),
        (" print spaced", "C  print spaced"),
        ("print a # b;  true", "C print a # b;  true"),
    ] {
        zsh.run(typed);
        assert!(zsh.told().contains(&said.to_owned()), "{said}: {zsh}");
        let last = zsh.moments.iter().rposition(|m| is_start(&m.mark));
        assert_eq!(zsh.told()[last.expect("a start")], said);
    }
}

// Each keeps a line out of the history, or changes how it is kept.
// zsh holds the last line all the same until the next, and hands that
// on.
#[test]
fn a_line_kept_out_of_history_is_still_said() {
    for (option, line) in [
        ("setopt hist_ignore_space", " hi  two"),
        ("setopt hist_ignore_dups", "print one"),
        ("setopt hist_ignore_all_dups", "print one"),
        ("setopt hist_no_store", "fc -l"),
        ("setopt hist_no_functions", "g() { true }"),
        ("setopt hist_verify", "hi  two"),
        ("zshaddhistory() { return 1 }", "hi  two"),
        ("zshaddhistory() { return 2 }", "hi  two"),
        ("HISTSIZE=1 SAVEHIST=0", "hi  two"),
        ("HISTORY_IGNORE='*'", "hi  two"),
    ] {
        let zshrc = format!("{PLAIN}alias hi=true\n{option}\n");
        let Some(mut zsh) = Zsh::at_a_prompt(&zshrc) else {
            return;
        };
        zsh.run("print one");
        let count = zsh.moments.len();
        zsh.run(line);
        assert_eq!(zsh.told_since(count)[0], format!("C {line}"), "{option}");
    }
}

#[test]
fn a_command_of_several_lines_is_one_command_typed_or_pasted() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.send("for i in 1\r");
    zsh.until_shown("for>");
    zsh.run("do true; done");
    let prompts = 3;
    zsh.paste("true\nfalse");
    zsh.until_shown("false");
    zsh.send("\r");
    zsh.until_prompts(prompts);
    assert_eq!(
        zsh.told_since(count),
        [
            "S",
            "C for i in 1\ndo true; done",
            "D 0",
            "A",
            "B",
            "C true\nfalse",
            "D 1",
            "A",
            "B"
        ]
    );
}

#[test]
fn lines_typed_ahead_are_a_command_each() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.send("true\rfalse\rtrue\r");
    zsh.until_prompts(4);
    assert_eq!(
        zsh.told_since(count),
        [
            "C true", "D 0", "A", "B", "C false", "D 1", "A", "B", "C true", "D 0", "A", "B"
        ]
    );
}

// Tabs, an escape, a bell, `;`, `%` and letters of two and three
// bytes: pasted, as the line editor takes them so.
#[test]
fn any_byte_a_line_can_hold_is_read_as_it_was_typed() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let line = ": 'a\tb\u{1b}[31m\u{7};%41 \u{e9}\u{6f22}\u{1f600}\u{7f}'";
    zsh.paste(line);
    zsh.until_shown("41");
    zsh.run("");
    assert_eq!(zsh.told()[3], format!("C {line}"), "{zsh}");
}

// In the plain locale a byte is a letter whatever it is. `print -z`
// puts the line where typing would, and Enter runs it.
#[test]
fn every_byte_a_command_line_can_hold_goes_through_the_script() {
    let Some(mut zsh) = Zsh::start(&How {
        set: &[("LANG", "C"), ("LC_ALL", "C")],
        ..HOW
    }) else {
        return;
    };
    zsh.until_prompts(1);
    zsh.run(
        "all=; for i in {1..255}; do printf -v byte \"\\\\x$(( [##16] i ))\"; all+=$byte; done",
    );
    let count = zsh.moments.len();
    zsh.run("print -rz -- \": ${(qq)all}\"");
    zsh.run("");
    let ShellMark::CommandStart(CommandLine::Said(line)) = &zsh.moments[count + 4].mark else {
        panic!("no line: {zsh}");
    };
    let mut expected = b": '".to_vec();
    for byte in 1..=u8::MAX {
        if byte == b'\'' {
            expected.extend_from_slice(b"'\\''");
        } else {
            expected.push(byte);
        }
    }
    expected.push(b'\'');
    assert_eq!(line.as_bytes(), expected);
}

// By bytes and not by letters: 32,767 letters of two bytes each and
// the two before them are 64 KiB, and one letter more is past it. The
// reader takes a longer line for one that is too long as well, so what
// the script itself said is looked for in its bytes.
#[test]
fn a_line_is_too_long_past_64_kib_of_bytes_and_the_script_says_so_itself() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (length, letter, too_long) in [
        (65_534, "x", false),
        (65_535, "x", true),
        (32_767, "\u{e9}", false),
        (32_768, "\u{e9}", true),
    ] {
        let line = format!("print -z -- ': '${{(pl:{length}::{letter}:)}}");
        zsh.run(&line);
        let (count, bytes) = (zsh.moments.len(), zsh.bytes.len());
        zsh.run("");
        let said = &zsh.told_since(count)[0];
        let itself = holds(&zsh.bytes[bytes..], b";line-too-long;");
        assert_eq!(itself, too_long, "{length} of {letter}");
        if too_long {
            assert_eq!(said, "C too long", "{length} of {letter}");
        } else {
            assert_eq!(
                said.strip_prefix("C : "),
                Some(letter.repeat(length).as_str()),
                "{length} of {letter}"
            );
        }
    }
}

fn holds(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|part| part == wanted)
}

#[test]
fn a_job_in_the_background_ends_its_command_at_once() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("sleep 1000 &");
    zsh.run("kill %1; wait");
    let told = zsh.told_since(count);
    assert_eq!(told[..4], ["C sleep 1000 &", "D 0", "A", "B"]);
    assert_eq!(told[4], "C kill %1; wait");
}

#[test]
fn a_command_stopped_ends_and_fg_is_a_command_of_its_own() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    // It says when it is the one in front, at its start and again.
    // And it starts no program of its own: a stop that comes as a
    // shell starts one may stop that program before it is one, and
    // the shell, which waits for it to be, is then never stopped
    // itself (Linux, `vfork`). The stop is sent as "ready" is read,
    // which is just when a `sleep` after it would be starting.
    zsh.run("print \"trap 'echo again' CONT; echo ready; while :; do :; done\" > job");
    let count = count + 4;
    zsh.send("sh job\r");
    zsh.until("its start", |zsh| zsh.rows().contains(&"ready".to_owned()));
    zsh.send("\x1a");
    zsh.until_prompts(3);
    zsh.send("fg\r");
    zsh.until("its going on", |zsh| {
        zsh.rows().contains(&"again".to_owned())
    });
    zsh.send("\x03");
    zsh.until_prompts(4);
    let told = zsh.told_since(count);
    assert_eq!(told[0], "C sh job");
    // 128 and the signal's number, which differs from system to system.
    let stopped = told[1].strip_prefix("D 1").expect("a code past 128");
    assert_eq!(stopped.len(), 2, "{told:?}");
    assert_eq!(told[2..], ["A", "B", "C fg", "D 130", "A", "B"]);
}

#[test]
fn a_command_interrupted_ends_with_its_signals_code() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.send("sh -c 'echo \"r\"eady; exec sleep 1000'\r");
    zsh.until("its start", |zsh| zsh.rows().contains(&"ready".to_owned()));
    zsh.send("\x03");
    zsh.until_prompts(2);
    assert_eq!(zsh.told_since(count)[1..], ["D 130", "A", "B"]);
}

// The PTY's end says it: nothing is left to say it with.
#[test]
fn a_command_that_ends_the_shell_has_a_start_and_no_end() {
    for line in ["exit 3", "exec /bin/echo gone"] {
        let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
            return;
        };
        let count = zsh.moments.len();
        zsh.send(format!("{line}\r"));
        zsh.until_ended();
        assert_eq!(zsh.told_since(count), [format!("C {line}")]);
    }
}

#[test]
fn a_shell_that_ends_by_tmout_says_no_more() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("TMOUT=1");
    zsh.until_ended();
    assert_eq!(zsh.told_since(count), ["C TMOUT=1", "D 0", "A", "B"]);
}

#[test]
fn marks_reach_the_terminal_when_the_shells_output_goes_to_a_file() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run("exec > out 2> err");
    zsh.run("print kept");
    assert_eq!(
        zsh.told_since(count),
        [
            "C exec > out 2> err",
            "D 0",
            "A",
            "B",
            "C print kept",
            "D 0",
            "A",
            "B"
        ]
    );
    assert!(zsh.read_home("out").contains("kept"));
    for file in ["out", "err"] {
        assert!(!zsh.read_home(file).contains("133;"), "{file}");
    }
}
