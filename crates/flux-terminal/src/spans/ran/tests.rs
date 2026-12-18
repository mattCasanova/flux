//! Which line each block keeps, as the marks and the submits come.
//! Each test names the wrong build it fails on.

use std::time::Instant;

use flux_testlog::{at, logged};
use log::Level;

use super::*;

/// Plays `steps` into `t`, a row apart: `A`, `B`, `C` and `D` are
/// the shell's marks, `-` is keys or a paste of the user's on the
/// main screen, `^C` is Ctrl+C from the box at a prompt, and `>text`
/// is `text` submitted.
fn play(t: &mut SpanTracker, steps: &[impl AsRef<str>]) {
    let now = Instant::now();
    for (row, step) in (0..).zip(steps) {
        match step.as_ref() {
            "A" => t.prompt_start(row),
            "B" => t.prompt_end(row, 2),
            "C" => t.output_start(row, now, None),
            "D" => t.command_end(row, Some(0), now),
            "-" => t.typed(),
            "^C" => t.interrupted_at_prompt(),
            sent => t.submitted(sent.strip_prefix('>').unwrap()),
        }
    }
}

/// What each block ran, oldest first.
fn rans(steps: &[impl AsRef<str>]) -> Vec<Ran> {
    let mut t = SpanTracker::new();
    play(&mut t, steps);
    t.entries().map(|entry| entry.ran.clone()).collect()
}

fn kept(line: &str) -> Ran {
    Ran::Kept {
        line: line.into(),
        folder: None,
        git: None,
    }
}

/// The block a `C` opens keeps the line, and the folder the shell
/// was in at that `C`. A block no `C` opened ran nothing. (Fails a
/// build that keeps nothing, or drops the folder.)
#[test]
fn the_block_a_start_opens_keeps_the_line_and_its_folder() {
    let mut t = SpanTracker::new();
    play(&mut t, &["A", "B", ">ls -la"]);
    t.output_start(3, Instant::now(), Some(Path::new("/tmp/one")));
    play(&mut t, &["D", "A"]);
    let rans: Vec<Ran> = t.entries().map(|entry| entry.ran.clone()).collect();
    let folder = Some(PathBuf::from("/tmp/one"));
    let ls = Ran::Kept {
        line: "ls -la".into(),
        folder,
        git: None,
    };
    assert_eq!(rans, [ls, Ran::Nothing]);
}

/// Two lines before a `C`: neither block keeps one, and a third
/// line is no better. (Fails a build that joins them, or keeps the
/// first or the last.)
#[test]
fn a_second_line_before_the_start_keeps_none() {
    let steps = ["A", "B", ">one", ">two", "C", "D", "A", "B", "C"];
    assert_eq!(rans(&steps), [Ran::NotKept, Ran::NotKept]);
    let steps = ["A", "B", ">a", ">b", ">c", "C"];
    assert_eq!(rans(&steps), [Ran::NotKept]);
}

/// A prompt drawn again between the submit and its `C` (a resize, a
/// transient prompt) leaves the line waiting, on either arm of a
/// prompt's start: the redraw of the prompt waiting, and a new
/// prompt after a closed block. (Fails a build that lets the line
/// go at any `A`.)
#[test]
fn a_prompt_drawn_again_leaves_the_line_waiting() {
    let steps = ["A", "B", ">ls", "A", "B", "C"];
    assert_eq!(rans(&steps), [kept("ls")]);
    let steps = ["A", "B", ">one", "C", "D", ">two", "A", "B", "C"];
    assert_eq!(rans(&steps), [kept("one"), kept("two")]);
}

/// A `D` that closes a block no `C` opened says the shell read a
/// line and ran nothing, not that the line is gone. Zsh with
/// `HIST_VERIFY` ends the prompt so for `!!` and puts `echo one` back
/// on its own line: ` two` then runs `echo one two`, and keeps no
/// line; the command after keeps its own. So too `ls` and `!!` sent
/// together: `ls`'s start takes what waits, and `!!` puts `ls` back.
/// The cost, pinned: after zsh's own failed `!nosuch`, the line gone,
/// the next keeps none. Wrong build: the end lets the line go, as
/// e398122 did (" two", "cd /b" and "two" kept).
#[test]
fn an_end_with_no_start_costs_the_next_command_its_line() {
    let verify = [
        &["A", "B", ">echo one", "C", "D"][..],
        &["A", "B", ">!!", "D"],
        &["A", "B", "> two", "C", "D"],
        &["A", "B", ">ls", "C"],
    ];
    let ran = [kept("echo one"), Ran::Nothing, Ran::NotKept, kept("ls")];
    assert_eq!(rans(&verify.concat()), ran);
    let together = [
        &["A", "B", ">ls", ">!!", "C", "D"][..],
        &["A", "B", "D"],
        &["A", "B", ">cd /b", "C"],
    ];
    let ran = [Ran::NotKept, Ran::Nothing, Ran::NotKept];
    assert_eq!(rans(&together.concat()), ran);
    let nosuch = ["A", "B", ">!nosuch", "D", "A", "B", ">two", "C"];
    assert_eq!(rans(&nosuch), [Ran::Nothing, Ran::NotKept]);
}

/// A plain line waiting at an end with no start: the end does not
/// say the line is gone. Zsh with `hist_verify` and its own
/// `histchars` (`@@` for `!!`, which Flux does not know) expands the
/// line, ends the prompt with no start, and puts `echo one` back:
/// `x` then runs `echo onex`. So the command after keeps no line.
/// (Fails a build where that end lets a waiting line go: "x" kept,
/// as a live zsh run of that build showed.)
#[test]
fn a_plain_line_waiting_at_an_end_with_no_start_is_not_kept() {
    let steps = ["A", "B", ">make", "D", "A", "B", ">x", "C"];
    assert_eq!(rans(&steps), [Ran::Nothing, Ran::NotKept]);
}

/// Ctrl+C at a prompt: zsh ends the prompt with no start, which lets
/// go what the interrupt left, and bash starts and ends a block for
/// it, which keeps none; either way the command after keeps its line.
/// (Fails a build where that end leaves keys waiting, as it does
/// after a submit: "ls" would keep none.)
#[test]
fn after_ctrl_c_at_a_prompt_the_next_command_keeps_its_line() {
    let zsh = ["A", "B", "^C", "D", "A", "B", ">ls", "C"];
    assert_eq!(rans(&zsh), [Ran::Nothing, kept("ls")]);
    let bash = ["A", "B", "^C", "C", "D", "A", "B", ">ls", "C"];
    assert_eq!(rans(&bash), [Ran::NotKept, kept("ls")]);
}

/// A submit behind Ctrl+C at a prompt may still wait unread when the
/// interrupt's start comes: bash with `histverify`, sent Ctrl+C and
/// `!!` together, starts and ends a block for the Ctrl+C, then puts
/// `echo one` back on its line with a new prompt and no mark. ` z`
/// then runs `echo one z`, and keeps no line. (Fails a build where
/// that submit makes what waits unknown, not several: " z" kept, as
/// a live bash run of that build showed.)
#[test]
fn a_submit_behind_ctrl_c_at_a_prompt_outlives_its_start() {
    let steps = [
        &["A", "B", "^C", ">!!", "C", "D"][..],
        &["A", "B", "A", "B", "> z", "C"],
    ];
    assert_eq!(rans(&steps.concat()), [Ran::NotKept, Ran::NotKept]);
}

/// The race once known: `a` and `b` sent before `a` starts, `a`
/// ends, and `c` is sent before `b` starts. Two lines were sent
/// before `a`'s start, so it leaves keys waiting: `b`'s block keeps
/// no line, never "c", and `c`'s own keeps none either. (Fails a
/// build where that start leaves nothing waiting: `b`'s block keeps
/// "c".)
#[test]
fn a_line_sent_before_a_queued_start_is_not_kept_by_it() {
    let steps = [
        &["A", "B", ">a", ">b", "C", "D"][..],
        &["A", "B", ">c", "C", "D"],
        &["A", "B", "C"],
    ];
    let ran = [Ran::NotKept, Ran::NotKept, Ran::NotKept];
    assert_eq!(rans(&steps.concat()), ran);
}

/// A line sent behind another before its start may still wait when
/// that start comes: bash with `histverify` reads `!!`, puts
/// `git status` back on its own line and draws its prompt, with no
/// mark. The start leaves keys waiting, so `cd /tmp` (run as
/// `git statuscd /tmp`) keeps no line, and the one after keeps its
/// own. (Fails a build where that start leaves nothing waiting:
/// "cd /tmp" kept.)
#[test]
fn a_line_sent_behind_another_outlives_its_start() {
    let steps = [
        &["A", "B", ">git status", ">!!", "C", "D"][..],
        &["A", "B"],
        &["A", "B", ">cd /tmp", "C", "D"],
        &["A", "B", ">ls", "C"],
    ];
    let ran = [Ran::NotKept, Ran::NotKept, kept("ls")];
    assert_eq!(rans(&steps.concat()), ran);
}

/// A `D` with no open block (the first `precmd` of a session, or a
/// second `D`) leaves the line, and so does one that closes a block
/// that ran. (Fails a build that lets the line go at every `D`.)
#[test]
fn an_end_that_closes_no_empty_block_leaves_the_line() {
    assert_eq!(rans(&[">ls", "D", "A", "B", "C"]), [kept("ls")]);
    let steps = ["A", "B", ">one", "C", "D", ">two", "D", "A", "B", "C"];
    assert_eq!(rans(&steps), [kept("one"), kept("two")]);
    let steps = ["A", "B", ">one", "C", ">two", "D", "A", "B", "C"];
    assert_eq!(rans(&steps), [kept("one"), kept("two")]);
}

/// A line the shell may expand history in is not the line it runs:
/// it keeps none. A `!` before a blank, `=`, `(` or the line's end
/// expands nothing; one before `?` (`!?str`), a quote (zsh reads
/// `!"` itself) or a name (`${!name}`) may. (Fails a build that
/// keeps every line: `!!` kept; that takes every `!` for one:
/// `[ ! -f x ]` not kept; or that takes `?` or `"` for a blank.)
#[test]
fn a_line_that_may_expand_history_is_not_kept() {
    for line in [
        "!!",
        "!$",
        "!-2",
        "echo !!",
        "^a^b",
        " ^a^b",
        "ls !x",
        "echo 'hi!x'",
        "!?str",
        "echo \"hi!\"",
        "echo ${!name}",
    ] {
        assert!(expands_history(line), "{line:?}");
        assert_eq!(
            rans(&["A", &format!(">{line}"), "C"]),
            [Ran::NotKept],
            "{line:?}"
        );
    }
    for line in [
        "[ ! -f x ]",
        "a != b",
        "echo hi!",
        "!(x)",
        "ls",
        "x ^ y",
        "!\tx",
    ] {
        assert!(!expands_history(line), "{line:?}");
    }
    assert_eq!(rans(&["A", ">a != b", "C"]), [kept("a != b")]);
}

/// A blank line or a comment keeps no line, and leaves what waits
/// unknown until a start or an end settles it. Bash starts and ends
/// a command for it: that block keeps none, and the command after
/// keeps its own. Zsh with interactive comments ends the prompt with
/// no start, which may mean a line put back (see
/// `an_end_with_no_start_costs_the_next_command_its_line`), and fish
/// draws its prompt again and nothing more: in both the command
/// after keeps none, the known loss, pinned. (Fails a build that
/// keeps them, joins them to the next line, or lets them leave
/// nothing waiting.)
#[test]
fn a_blank_or_a_comment_keeps_no_line() {
    for nothing in ["# note", "  # note", "#", "   ", "\n", ""] {
        let sent = format!(">{nothing}");
        let bash = ["A", "B", &sent, "C", "D", "A", "B", ">ls", "C"];
        assert_eq!(rans(&bash), [Ran::NotKept, kept("ls")], "{nothing:?}");
        let zsh = ["A", "B", &sent, "D", "A", "B", ">ls", "C"];
        assert_eq!(rans(&zsh), [Ran::Nothing, Ran::NotKept], "{nothing:?}");
        let fish = ["A", "B", &sent, "A", "B", ">ls", "C"];
        assert_eq!(rans(&fish), [Ran::NotKept], "{nothing:?}");
    }
    for line in ["echo #", "x # y", " ls"] {
        assert_eq!(rans(&["A", &format!(">{line}"), "C"]), [kept(line)]);
    }
}

/// A comment, then a line sent before the shell has read the
/// comment: bash's start for the comment finds what waits unknown,
/// so its block keeps no line, and so does the command's. (Fails a
/// build where a comment leaves nothing waiting: the comment's block
/// would keep "ls".)
#[test]
fn a_line_sent_before_a_comment_is_read_goes_to_no_block() {
    let steps = ["A", "B", "># note", ">ls", "C", "D", "A", "C"];
    assert_eq!(rans(&steps), [Ran::NotKept, Ran::NotKept]);
}

/// A blank or a comment sent while a line waits makes it unknown:
/// bash starts a command for a comment (its prompt's own hooks), and
/// that start must not take the line from before. (Fails a build
/// where a comment changes nothing: the comment's block would keep
/// `!nosuch`.)
#[test]
fn a_blank_or_a_comment_while_a_line_waits_makes_it_unknown() {
    for nothing in ["# note", "   "] {
        let sent = format!(">{nothing}");
        let steps = ["A", "B", ">!nosuch", "A", "B", &sent, "C", "D"];
        assert_eq!(rans(&steps), [Ran::NotKept], "{nothing:?}");
    }
}

/// Bash's failed history expansion, and a fish syntax error, draw a
/// prompt with no `C` and no `D` (an `A`, with or without its `B`):
/// the line waits on, and the next command keeps none. The known
/// loss, pinned: lost, not wrong.
#[test]
fn a_line_the_shell_dropped_costs_the_next_its_line() {
    let bash = ["A", "B", ">!nosuch", "A", "B", ">ls", "C"];
    let bare = ["A", "B", ">!nosuch", "A", ">ls", "C"];
    let fish = ["A", "B", ">)", "A", "B", ">ls", "C"];
    for steps in [&bash[..], &bare, &fish] {
        assert_eq!(rans(steps), [Ran::NotKept], "{steps:?}");
    }
}

/// A `C` while a command runs opens nothing, and the line waiting
/// goes with a word in the log; with none waiting, nothing is said.
/// Keys typed to the command stay unknown through it: the shell read
/// none of them for it. (Fails a build that leaves the line for the
/// next block; and one where that start lets what waits go, as
/// before: the last block would keep "x".)
#[test]
fn a_start_while_a_command_runs_lets_the_line_go() {
    let steps = ["A", "B", ">one", "C", ">two", "C", "D", "A", "B", "C"];
    let (ran, log) = logged(|| rans(&steps));
    assert_eq!(ran, [kept("one"), Ran::NotKept]);
    assert_eq!(at(&log, Level::Warn).len(), 1, "{log:?}");
    let (ran, log) = logged(|| rans(&["A", "B", ">one", "C", "C"]));
    assert_eq!(ran, [kept("one")]);
    assert_eq!(log, []);
    let typed = ["A", "B", ">one", "C", "-", "C", "D", "A", "B", ">x", "C"];
    assert_eq!(rans(&typed), [kept("one"), Ran::NotKept]);
}

/// A `C` with no prompt before it starts a block of its own, which
/// takes the line. (Fails a build where only a prompt's block does.)
#[test]
fn a_start_with_no_prompt_takes_the_line() {
    let steps = ["A", "B", ">one", "C", "D", ">two", "C"];
    assert_eq!(rans(&steps), [kept("one"), kept("two")]);
    assert_eq!(rans(&[">x", "C"]), [kept("x")]);
}

/// Input that is no line submitted may sit on the shell's own line,
/// so the next command keeps no line, and the one after keeps its
/// own: keys typed while a command runs (`git st` while `sleep`
/// runs, then `atus` submitted: the shell runs `git status`), and a
/// key from the box at a prompt (Ctrl+P recalls a line the submit
/// is added to), with a line waiting or not. (Fails a build that
/// lets what waits go, rule f before: "atus" and "two" are kept.)
#[test]
fn input_that_is_no_line_costs_the_next_command_its_line() {
    let typed_ahead = ["A", "B", ">sleep 3", "C", "-", "D", "A", "B", ">atus", "C"];
    assert_eq!(rans(&typed_ahead), [kept("sleep 3"), Ran::NotKept]);
    let at_the_prompt = ["A", "B", "-", ">two", "C", "D", "A", "B", ">three", "C"];
    assert_eq!(rans(&at_the_prompt), [Ran::NotKept, kept("three")]);
    let with_a_line = ["A", "B", ">one", "-", ">two", "C"];
    assert_eq!(rans(&with_a_line), [Ran::NotKept]);
}

/// Keys may sit on the shell's line past the next Enter it reads:
/// typed ahead past an Enter (`ls⏎git st` while `sleep` runs: the
/// shell runs `ls`, then `git st` and `atus` as one line); Ctrl+P
/// behind a line the shell has not read (it recalls a line the next
/// submit is added to); keys behind a blank that zsh ends with no
/// start. No start takes them: each block keeps no line until the
/// next submit has started, and the one after keeps its own. Wrong
/// builds: a start that takes them, as before ("atus", "echo hi"
/// kept); an end with no start that lets them go ("ls" kept).
#[test]
fn keys_outlive_the_starts_before_the_next_submit() {
    let past_an_enter = [
        "A", "B", ">sleep", "C", "-", "D", "A", "B", "C", "D", "A", "B", ">atus", "C", "D", "A",
        "B", ">pwd", "C",
    ];
    let ran = [kept("sleep"), Ran::NotKept, Ran::NotKept, kept("pwd")];
    assert_eq!(rans(&past_an_enter), ran);
    let behind_a_line = [
        "A",
        "B",
        ">git status",
        "-",
        "C",
        "D",
        "A",
        "B",
        ">echo hi",
        "C",
    ];
    assert_eq!(rans(&behind_a_line), [Ran::NotKept, Ran::NotKept]);
    let behind_a_blank = ["A", "B", ">  ", "-", "D", "A", "B", ">ls", "C"];
    assert_eq!(rans(&behind_a_blank), [Ran::Nothing, Ran::NotKept]);
}

/// A line of [`KEEP_MOST`] bytes is kept; one byte more is not, and
/// says so. Counted in bytes: here two to a character. (Fails a
/// build that counts characters, or is off by one.)
#[test]
fn a_line_of_the_most_bytes_is_kept_and_one_more_is_too_long() {
    let most = "é".repeat(KEEP_MOST / 2);
    let over = format!("{most}a");
    assert_eq!(rans(&[format!(">{most}").as_str(), "C"]), [kept(&most)]);
    assert_eq!(rans(&[format!(">{over}").as_str(), "C"]), [Ran::TooLong]);
}

/// What re-running finds for each thing a block can have run.
#[test]
fn each_thing_ran_is_found_again_as_itself() {
    let folder = Some(PathBuf::from("/a"));
    let line = Ran::Kept {
        line: "ls".into(),
        folder: folder.clone(),
        git: None,
    };
    let found = [Ran::Nothing, line, Ran::NotKept, Ran::TooLong].map(|ran| ran.rerun());
    let line = Rerun::Line {
        line: "ls".into(),
        folder,
    };
    assert_eq!(
        found,
        [Rerun::NoBlock, line, Rerun::NotKept, Rerun::TooLong]
    );
}
