// A line handed to the shell whole, as Flux's box does it.

use std::thread;
use std::time::Duration;

use flux_shell::{hand_back_bytes, submit_bytes};
use flux_terminal::Prompt;

use crate::running::{HOW, How, PLAIN, SIZE, Zsh, is_start};

// What is on the prompt's rows as each command starts: the last blocks of
// no command that hold anything.
fn drawn_at_the_last_prompts(zsh: &mut Zsh) -> Vec<Vec<String>> {
    zsh.pane
        .blocks()
        .filter(|block| block.command().is_none())
        .map(|block| block.lines().map(|line| line.text().to_owned()).collect())
        .collect()
}

fn alone(line: &str) -> Vec<u8> {
    submit_bytes(8, line.as_bytes(), None)
}

#[test]
fn the_line_submitted_is_the_one_that_runs_that_is_said_drawn_once_and_kept_in_history() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}alias hi='print hello'\n")) else {
        return;
    };
    for line in [
        "true",
        "print -r -- 'a  b' \"$HOME\" `true` $(true)",
        "print -r -- 100%41%; print '\\x41\\\\' \\; : #",
        ": 'caf\u{e9} \u{6f22} \u{1f600}'",
        "hi there",
        "%false",
        "%% ;",
        "\\true",
    ] {
        let count = zsh.moments.len();
        zsh.submit(line);
        let told = zsh.told_since(count);
        assert_eq!(told[0], format!("C {line}"));
        assert_eq!(
            (told.len(), &told[2..]),
            (4, &["A".to_owned(), "B".to_owned()][..])
        );
        let drawn = drawn_at_the_last_prompts(&mut zsh);
        assert_eq!(drawn[drawn.len() - 2], [line]);
        let kept = history_before(&mut zsh);
        assert_eq!(kept, line);
    }
}

// The line before the one that asks.
fn history_before(zsh: &mut Zsh) -> String {
    zsh.submit(" print -rn -- $history[$((HISTCMD-1))] > $HOME/kept");
    zsh.read_home("kept")
}

#[test]
fn a_tab_a_control_character_and_two_lines_are_in_the_line_as_they_are_in_the_box() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for line in [
        "print -r -- 'a\tb'",
        ": '\u{1b}[31m \u{3} \u{4} \r \u{7f}'",
        "print one\nprint two",
        "for i in 1 2; do\n\tprint $i\ndone\n",
    ] {
        let count = zsh.moments.len();
        zsh.submit(line);
        let told = zsh.told_since(count);
        assert_eq!(told, [&format!("C {line}"), "D 0", "A", "B"]);
        assert_eq!(history_before(&mut zsh), line);
    }
}

#[test]
fn an_empty_line_and_one_that_does_not_parse_run_nothing() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    for line in ["", "  ", ")"] {
        zsh.submit(line);
    }
    assert_eq!(zsh.told_since(count), ["A", "B"].repeat(3));
    zsh.until_shown("parse error near");
}

#[test]
fn history_is_expanded_in_it_as_in_a_line_typed() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.submit("print one");
    zsh.submit("!! two");
    assert_eq!(zsh.told()[7], "C print one two");
    assert_eq!(history_before(&mut zsh), "print one two");
}

// Theirs may double what is typed, add to what is accepted, and take
// pastes, and none of it touches a line submitted.
#[test]
fn what_lay_on_the_line_and_their_own_widgets_change_nothing() {
    let theirs = r#"
self-insert() { LBUFFER+=$KEYS$KEYS }
accept-line() { BUFFER+=' added'; zle .accept-line }
bracketed-paste() { local it; zle .bracketed-paste it; LBUFFER+="pasted $it" }
for one in self-insert accept-line bracketed-paste; do zle -N $one; done
"#;
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{theirs}")) else {
        return;
    };
    // They do as they are written to.
    zsh.send(": ab\r");
    zsh.until_prompts(2);
    assert_eq!(zsh.told()[3], "C ::  aabb added");
    let count = zsh.moments.len();
    for before in [
        "",
        "junk",
        "\x1b[200~junk\nand more\x1b[201~",
        "one two\x01",
    ] {
        zsh.send([before.as_bytes(), &alone("print it")].concat());
        let prompts = zsh.prompts();
        zsh.until_prompts(prompts + 1);
    }
    let one = ["R 8 taken", "C print it", "D 0", "A", "B"];
    assert_eq!(zsh.told_since(count), one.repeat(4));
}

// As one that suggests the rest of a line does, and one that colors it.
#[test]
fn what_a_plugin_shows_after_the_line_is_not_left_after_another() {
    let theirs = "self-insert() { zle .self-insert; POSTDISPLAY=' suggested'
region_highlight=('0 4 fg=red') }\nzle -N self-insert\n";
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{theirs}")) else {
        return;
    };
    zsh.send("ab");
    zsh.until_shown("ab suggested");
    zsh.submit("true");
    assert_eq!(drawn_at_the_last_prompts(&mut zsh)[0], ["true"]);
    zsh.send("ab");
    zsh.until_shown("ab suggested");
    zsh.ask(1);
    assert!(!zsh.last(|_| true).shows("suggested"), "{zsh}");
}

// Each is a state typing may leave the line editor in.
#[test]
fn a_line_is_taken_whatever_the_line_editor_was_doing() {
    let vi = "bindkey -v\nautoload -U compinit; compinit -D\nzmodload zsh/complist\n\
              zstyle ':completion:*' menu select\nmkdir -p aa_1 aa_2\n";
    let emacs = vi.replace("-v", "-e");
    for (keys, states) in [
        (
            vi,
            &[
                "ab", "ab\x1b", "ab\x1bv0", "ab\x1bd", "ab\x1bc2", "ab\x1b3", "ab\x1b/a", "cd \t\t",
            ][..],
        ),
        (
            &emacs,
            &["ab", "ab\x12a", "\x1b3", "cd \t\t", "ab\x00\x01", "a\x1bx"][..],
        ),
    ] {
        let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{keys}")) else {
            return;
        };
        for before in states {
            let count = zsh.moments.len();
            zsh.send(before);
            zsh.more_comes();
            zsh.submit("print it");
            assert_eq!(
                zsh.told_since(count),
                ["C print it", "D 0", "A", "B"],
                "{before:?} {zsh}"
            );
            zsh.send(before);
            zsh.more_comes();
            zsh.ask(1);
            let back = zsh.last(|_| true);
            assert_eq!(back.up_to_the_cursor(), "", "{before:?} {zsh}");
            zsh.submit("print it");
            assert_eq!(zsh.told_since(count + 5)[0], "C print it", "{before:?}");
            zsh.moments.clear();
        }
    }
}

// A limit: a key that waits for another takes the first byte of what comes
// next. The ask is what comes first, so it is the one that is lost, and no
// Enter is in it: nothing runs.
#[test]
fn a_key_left_half_typed_spoils_the_ask_after_it_and_not_the_submit_after_that() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for before in ["ab\x18", "ab\x16"] {
        let count = zsh.moments.len();
        zsh.send([before.as_bytes(), &hand_back_bytes(1, None)].concat());
        zsh.until_shown("[=133;2~1;;3");
        zsh.send(submit_bytes(2, b"print it", Some(1)));
        let prompts = zsh.prompts();
        zsh.until_prompts(prompts + 1);
        let told = ["R 2 taken", "C print it", "D 0", "A", "B"];
        assert_eq!(zsh.told_since(count), told);
    }
}

const OPTIONS: &str = "setopt ksh_arrays sh_word_split no_unset err_return warn_create_global \
    warn_nested_var all_export no_clobber append_create glob_subst null_glob csh_null_glob \
    rc_quotes no_function_argzero ksh_glob sh_glob posix_builtins no_short_loops no_equals \
    c_bases octal_zeroes ignore_braces ignore_close_braces pipe_fail no_multibyte\n";

const KEY_TIMEOUT: &str = "bindkey -v\nKEYTIMEOUT=1\n";

const SETTINGS: [(&str, &str, &str); 11] = [
    ("emacs", "bindkey -e\n", "junk"),
    ("vi, inserting", "bindkey -v\n", "junk"),
    ("vi, at a command", "bindkey -v\n", "junk\x1b"),
    ("vi, no time for a key", KEY_TIMEOUT, "junk"),
    ("vi, no time, at a command", KEY_TIMEOUT, "junk\x1b"),
    ("options", OPTIONS, "junk"),
    (
        "a line-init",
        "line() { zle -K vicmd }\nzle -N zle-line-init line\nbindkey -v\n",
        "ajunk",
    ),
    (
        "a line-init that puts every key back",
        "line() { bindkey -d; bindkey -v }\nzle -N zle-line-init line\n",
        "junk",
    ),
    (
        "a line-init that empties the keys",
        "line() { bindkey -rpM emacs '^['; bindkey -rpM viins '^[' }\nzle -N zle-line-init line\n",
        "junk",
    ),
    (
        "a slow hook",
        "slow() { sleep 1; print slow }\nprecmd_functions+=(slow)\n",
        "junk",
    ),
    ("no keymaps to look at", "typeset -a keymaps\n", "junk"),
];

#[test]
fn a_submit_and_a_hand_back_hold_under_every_setting() {
    for (named, zshrc, before) in SETTINGS {
        for set in [&[][..], &[("LANG", "C"), ("LC_ALL", "C")][..]] {
            let Some(mut zsh) = Zsh::start(&How {
                files: &[(".zshrc", &format!("{PLAIN}{zshrc}"))],
                set,
                ..HOW
            }) else {
                return;
            };
            zsh.until_prompts(1);
            let count = zsh.moments.len();
            zsh.send(before);
            zsh.submit("print 'caf\u{e9}'; false");
            zsh.send(before);
            zsh.ask(9);
            assert_eq!(
                zsh.told_since(count),
                [
                    "C print 'caf\u{e9}'; false",
                    "D 1",
                    "A",
                    "B",
                    "R 9 line junk"
                ],
                "{named} {set:?}"
            );
            assert_eq!(zsh.last(|_| true).up_to_the_cursor(), "", "{named}");
            zsh.submit("true");
            assert_eq!(zsh.told_since(count + 5)[0], "C true", "{named} {set:?}");
        }
    }
}

fn is_open(zsh: &Zsh) -> bool {
    zsh.pane.prompt() == Prompt::Open
}

// Then the shell reads the rest at a prompt of its own, and says so: the
// keys are the shell's there. A line that comes all the same is refused.
#[test]
fn an_unfinished_line_goes_on_and_none_is_taken_there() {
    for typed in [b"for i in 1 2\r".to_vec(), alone("for i in 1 2")] {
        let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
            return;
        };
        let count = zsh.moments.len();
        assert!(is_open(&zsh));
        zsh.send(typed);
        zsh.until("its going on", |zsh| zsh.told().contains(&"S".to_owned()));
        assert!(!is_open(&zsh));
        zsh.send(submit_bytes(9, b"do rm; done", None));
        zsh.until_replied(9);
        zsh.send("do print $i; done\r");
        zsh.until_prompts(2);
        assert!(is_open(&zsh));
        let mut told = zsh.told_since(count);
        told.retain(|word| word != "R 8 taken");
        let line = "C for i in 1 2\ndo print $i; done";
        assert_eq!(told, ["S", "R 9 not at a prompt", line, "D 0", "A", "B"]);
    }
}

#[test]
fn a_line_that_strays_to_what_a_command_reads_is_refused() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (line, asks, typed, says) in [
        (
            "x=old; vared -p 'edit: ' x; print is $x",
            "edit: old",
            "er\r",
            "is older",
        ),
        (
            "select x in one two; do print is $x; break; done",
            "?#",
            "2\r",
            "is two",
        ),
    ] {
        let prompts = zsh.prompts();
        zsh.send(alone(line));
        zsh.until_shown(asks);
        let count = zsh.moments.len();
        zsh.send(submit_bytes(9, b"rm x", None));
        zsh.until_replied(9);
        zsh.send(hand_back_bytes(10, None));
        zsh.until_replied(10);
        zsh.send(typed);
        zsh.until_prompts(prompts + 1);
        assert_eq!(
            zsh.told_since(count),
            [
                "R 9 not at a prompt",
                "R 10 not at a prompt",
                "D 0",
                "A",
                "B"
            ]
        );
        assert!(zsh.rows().contains(&says.to_owned()), "{zsh}");
        zsh.moments.clear();
    }
}

// A limit: zsh asks before any hook of a command's runs, and with no line
// editor.
#[test]
fn a_line_typed_that_zsh_would_correct_leaves_its_prompt_open_and_one_submitted_does_not() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}setopt correct\n")) else {
        return;
    };
    for (sent, open) in [(b"pritn a\r".to_vec(), true), (alone("pritn b"), false)] {
        let prompts = zsh.prompts();
        zsh.send(sent);
        zsh.until_shown("[nyae]");
        assert_eq!(is_open(&zsh), open);
        // Once it has asked, zsh looks for keys typed ahead, and answers
        // with an `n` of its own where there is one.
        thread::sleep(Duration::from_millis(100));
        zsh.send("y");
        zsh.until_prompts(prompts + 1);
        zsh.run("clear");
    }
}

// As it changes a line typed: it is the last to have one, whoever set it.
#[test]
fn a_line_finish_of_theirs_that_changes_the_line_changes_one_submitted_too() {
    let theirs = "adds() { BUFFER+=' added' }\nzle -N zle-line-finish adds\n";
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{theirs}")) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.run(": typed");
    zsh.submit(": submitted");
    let told = zsh.told_since(count);
    assert_eq!(
        [&told[0], &told[4]],
        ["C : typed added", "C : submitted added"]
    );
}

const END: usize = "\x1b[201~".len();

// Each as a terminal leaves one that it dropped a part of.
fn cut_ones() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    let whole = submit_bytes(8, b"print -r -- a/b;:", None);
    let at = |text: &[u8]| {
        whole
            .windows(text.len())
            .position(|part| part == text)
            .expect("it is there")
    };
    let end = whole.len() - END;
    let without = |from: usize, to: usize| [&whole[..from], &whole[to..]].concat();
    vec![
        (
            "no end, and no count",
            whole[..at(b"/b")].to_vec(),
            "R 8 cut",
        ),
        (
            "no end, and a part of the count",
            whole[..end - 1].to_vec(),
            "R 8 cut",
        ),
        ("its middle", without(at(b"-r"), at(b"/b")), "R 8 cut"),
        ("one byte", without(at(b"/b"), at(b"/b") + 1), "R 8 cut"),
        ("all but its number", without(at(b"8;") + 2, end), "R 8 cut"),
        (
            "a part of its number",
            whole[..=at(b"8;")].to_vec(),
            "R ? cut",
        ),
        ("all but its key", without(at(b"8;"), end), "R ? cut"),
    ]
}

// Under a KEYTIMEOUT too short for zsh to wait for the rest by itself, and
// under its own.
#[test]
fn a_cut_line_never_runs_leaves_nothing_and_the_next_is_right() {
    for timeout in ["", "KEYTIMEOUT=1\n"] {
        let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}{timeout}")) else {
            return;
        };
        for (named, cut, said) in cut_ones() {
            zsh.moments.clear();
            zsh.send(&cut);
            zsh.until(named, |zsh| !zsh.moments.is_empty());
            zsh.ask(9);
            assert_eq!(zsh.told(), [said, "R 9 line "], "{named}");
            assert_eq!(zsh.last(|_| true).up_to_the_cursor(), "", "{named}");
            zsh.submit("true");
            assert_eq!(zsh.told()[2..], ["C true", "D 0", "A", "B"], "{named}");
        }
    }
}

// What was sent after one that lost its end is read with it, and is served
// all the same.
#[test]
fn what_follows_a_cut_line_in_one_write_is_read_as_if_it_had_not_been_cut() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (named, cut, said) in cut_ones() {
        zsh.moments.clear();
        zsh.send("lay");
        zsh.send([&*cut, &cut, &hand_back_bytes(9, None)].concat());
        zsh.until_replied(9);
        assert_eq!(zsh.told(), [said, said, "R 9 line lay"], "{named}");

        zsh.moments.clear();
        zsh.send([&*cut, &submit_bytes(10, b"true", None)].concat());
        zsh.until_prompts(1);
        assert_eq!(
            zsh.told(),
            [said, "R 10 taken", "C true", "D 0", "A", "B"],
            "{named}"
        );
    }
}

#[test]
fn an_ask_that_is_cut_empties_nothing() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let ask = hand_back_bytes(123, None);
    let end = ask.len() - END;
    let without = |from: usize, to: usize| [&ask[..from], &ask[to..]].concat();
    zsh.send("lay");
    for (cut, said) in [
        (without(end - 1, end), "R 123 cut"),
        (ask[..end - 1].to_vec(), "R 123 cut"),
        (ask[..end - 3].to_vec(), "R ? cut"),
        // Its number is another by then.
        (without(end - 5, end - 4), "R 13 cut"),
    ] {
        zsh.moments.clear();
        zsh.send(cut);
        zsh.until(said, |zsh| !zsh.moments.is_empty());
        assert_eq!(zsh.told(), [said]);
    }
    zsh.moments.clear();
    zsh.ask(9);
    assert_eq!(zsh.told(), ["R 9 line lay"]);
}

// It comes a part at a time, as from a program that is slow to write it.
#[test]
fn a_line_that_comes_slowly_is_whole() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}KEYTIMEOUT=1\n")) else {
        return;
    };
    let count = zsh.moments.len();
    for part in alone("print -r -- a/b").chunks(9) {
        zsh.send(part);
        thread::sleep(Duration::from_millis(100));
    }
    zsh.until_prompts(2);
    assert_eq!(
        zsh.told_since(count),
        ["R 8 taken", "C print -r -- a/b", "D 0", "A", "B"]
    );
}

// The terminal keeps a few thousand bytes for a program that reads lines, and
// drops the rest with no word. A Mac keeps fewer than Linux, so the line is
// longer than either holds.
#[test]
fn a_long_line_sent_while_a_command_runs_is_cut_and_does_not_run() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    let long = format!(": {}", "a/".repeat(3_000));
    zsh.send(alone("sleep 0.5"));
    zsh.until("its start", |zsh| zsh.moments.len() > count + 1);
    zsh.send(submit_bytes(9, long.as_bytes(), None));
    zsh.until_replied(9);
    zsh.ask(10);
    assert_eq!(
        zsh.told_since(count + 1),
        ["C sleep 0.5", "D 0", "A", "B", "R 9 cut", "R 10 line "]
    );
    zsh.moments.clear();
    zsh.submit(&long);
    assert_eq!(zsh.told()[0], format!("C {long}"));
}

// The word of a submit may have been lost on its way, and the submit too.
#[test]
fn every_reply_says_which_submit_was_taken_last() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let long = submit_bytes(7, b"rm x", None);
    let cut = long
        .strip_suffix(b"8\x1b[201~")
        .expect("a count and an end");
    zsh.ask(1);
    zsh.send(submit_bytes(2, b"", None));
    zsh.until_prompts(2);
    zsh.ask(3);
    zsh.send(submit_bytes(4, b"for i in 1", None));
    zsh.until("its going on", |zsh| zsh.told().contains(&"S".to_owned()));
    zsh.ask(5);
    zsh.send("do sleep 0.3; done\r");
    zsh.until("its start", |zsh| is_start(&zsh.last(|_| true).mark));
    // An interrupt empties what the terminal holds for the shell.
    zsh.send(submit_bytes(6, b"rm x", None));
    zsh.send("\x03");
    zsh.until_prompts(3);
    zsh.send([cut, &hand_back_bytes(8, None)].concat());
    zsh.until_replied(8);
    let replies = zsh.pane.latest().replies;
    let last: Vec<_> = replies.iter().map(|reply| (reply.to, reply.last)).collect();
    assert_eq!(
        last,
        [
            (Some(1), None),
            (Some(2), Some(2)),
            (Some(3), Some(2)),
            (Some(4), Some(4)),
            (Some(5), Some(4)),
            (Some(7), Some(4)),
            (Some(8), Some(4)),
        ]
    );
}

// It has no Enter in it, so a program that reads lines is given none.
#[test]
fn a_program_that_is_no_shell_shows_a_line_that_strays_and_runs_none_of_it() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    zsh.send(alone("cat; print done"));
    zsh.until("its start", |zsh| zsh.moments.len() > count + 1);
    zsh.send(alone("rm x"));
    zsh.until_shown("^[[=133;1~8;;rm x;8^[[201~");
    zsh.send("\x15");
    zsh.send("\x04");
    zsh.until_prompts(2);
    assert!(zsh.rows().contains(&"done".to_owned()), "{zsh}");
}

// What the box shows of a text before it runs is held to this by
// `flux-views`' tests: a tab goes to the next eighth column, and one whose
// stop is at the pane's edge or past it to the next row.
#[test]
fn several_lines_are_drawn_a_row_or_more_each_and_kept_as_lines() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let full = format!(": {}", "x".repeat(78));
    let to_a_stop = format!(": {}", "x".repeat(66));
    let near_the_edge = format!(": {}", "x".repeat(72));
    for (submitted, drawn) in [
        (
            "for i in 1 2; do\n\tprint $i\ndone".to_owned(),
            vec!["for i in 1 2; do", "        print $i", "done"],
        ),
        (": 'a\n\nb'".to_owned(), vec![": 'a", "", "b'"]),
        // A full row leaves none after it.
        (format!("{full}\n: b"), vec![&full, ": b"]),
        (
            format!("{to_a_stop}\tb"),
            vec![&format!("{to_a_stop}    b")],
        ),
        (
            format!("{near_the_edge}\tb\tc"),
            vec![&near_the_edge, "b       c"],
        ),
    ] {
        let count = zsh.moments.len();
        zsh.submit(&submitted);
        assert_eq!(zsh.told_since(count)[0], format!("C {submitted}"));
        let blocks = drawn_at_the_last_prompts(&mut zsh);
        assert_eq!(blocks[blocks.len() - 2], drawn, "{submitted:?}");
    }
}

// A limit, and zsh's own: of a line of more rows than the terminal has it
// draws the last, under a mark. Its start says all of it.
#[test]
fn a_line_taller_than_the_pane_runs_whole_and_only_its_last_rows_are_kept() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let lines: Vec<String> = (1..=40_u8).map(|line| format!(": {line}")).collect();
    let whole = lines.join("\n");
    let count = zsh.moments.len();
    zsh.submit(&whole);
    assert_eq!(
        zsh.told_since(count),
        [&format!("C {whole}"), "D 0", "A", "B"]
    );
    let blocks = drawn_at_the_last_prompts(&mut zsh);
    let kept = &blocks[blocks.len() - 2];
    let rows = usize::from(SIZE.rows);
    assert_eq!(kept.len(), rows);
    assert_eq!(kept[1..], lines[40 - (rows - 1)..]);
    assert!(kept[0].starts_with('>'), "{kept:?}");
}

// As where what was typed ahead comes before a full box. It is no line a mark
// says, nor one a history keeps.
#[test]
fn a_line_of_more_than_a_mark_says_runs_whole() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let long = format!(": {}; print -rn -- done > kept", "x".repeat(128 * 1024));
    let count = zsh.moments.len();
    zsh.submit(&long);
    assert_eq!(zsh.told_since(count)[1..], ["D 0", "A", "B"]);
    assert_eq!(zsh.read_home("kept"), "done");
}
