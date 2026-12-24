use std::time::Duration;

use flux_blocks::{BlockId, BranchTold, CommandLine, DrawnPrompt, End, Ended, HiddenBytes, Runs};
use flux_paneframe::Facts;
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, nonce, ours};
use crate::strips::{feed, prompt, start};

const ALTERNATE: &str = "\x1b[?1049h\x1b[Hdrawn";
const MAIN: &str = "\x1b[?1049l";
const FAILED: End = End::Known {
    exit_code: 1,
    ran_for: Some(Duration::from_millis(12)),
};

fn moved(folder: &str) -> String {
    ours("F", &format!("folder={folder};"))
}

fn failed() -> String {
    ours("D;1", "ms=12;")
}

fn after(terminal: &mut Terminal, bytes: &str) -> Facts {
    feed(terminal, bytes);
    let facts = terminal.latest().facts;
    let again = terminal.latest();
    assert_eq!(again.frame, None);
    assert_eq!(again.facts, facts, "said with no frame too");
    facts
}

// No job's notice is written here, so what is no command's is a prompt's.
fn newest(terminal: &Terminal, is_a_command: bool) -> Option<BlockId> {
    terminal
        .blocks()
        .filter(|block| block.command().is_some() == is_a_command)
        .last()
        .map(|block| block.id())
}

// Its line is not said by the mark of `start`.
fn runs(command: Option<BlockId>) -> Option<Runs> {
    let block = command?;
    let line = CommandLine::NotKnown;
    let title = None;
    Some(Runs { block, line, title })
}

fn has_failed(command: Option<BlockId>) -> Option<Ended> {
    let block = command?;
    let how = FAILED;
    Some(Ended { block, how })
}

// How the last one ended, whichever that was.
fn how(facts: &Facts) -> Option<End> {
    facts.last_ended.map(|ended| ended.how)
}

#[test]
fn the_facts_go_with_the_marks_from_a_prompt_through_a_command_to_the_next() {
    let mut terminal = marked();
    assert_eq!(terminal.latest().facts, Facts::NONE);

    let in_a = after(&mut terminal, &moved("/a"));
    let only_a_folder = Facts {
        folder: Some(b"/a".to_vec().into()),
        ..Facts::NONE
    };
    assert_eq!(in_a, only_a_folder);

    let at_a_prompt = after(&mut terminal, &prompt());
    let first = newest(&terminal, false).expect("a prompt");
    let drawn_in = |block, folder: &[u8]| {
        Some(DrawnPrompt {
            block,
            folder: Some(folder.to_vec().into()),
            branch: None,
        })
    };
    assert_eq!(
        at_a_prompt,
        Facts {
            prompt: drawn_in(first, b"/a"),
            prompt_is_open: true,
            ..in_a
        }
    );

    let while_it_runs = after(&mut terminal, &["cmd\r\n", &start(), "1\r\n"].concat());
    let running = newest(&terminal, true);
    assert!(running.is_some());
    assert_eq!(
        while_it_runs,
        Facts {
            running: runs(running),
            prompt_is_open: false,
            ..at_a_prompt.clone()
        }
    );

    let ended = after(&mut terminal, &failed());
    assert_eq!(
        ended,
        Facts {
            last_ended: has_failed(running),
            last_failed: running,
            prompt_is_open: false,
            ..at_a_prompt
        }
    );

    let in_b = after(&mut terminal, &[moved("/b"), prompt()].concat());
    let second = newest(&terminal, false).expect("a prompt");
    assert!(second > first, "another prompt");
    assert_eq!(
        in_b,
        Facts {
            folder: Some(b"/b".to_vec().into()),
            prompt: drawn_in(second, b"/b"),
            prompt_is_open: true,
            ..ended
        }
    );
}

#[test]
fn a_prompt_is_open_from_its_end_until_a_line_is_taken_at_it_on_the_main_screen() {
    let mut terminal = marked();
    let (drawing, drawn) = (ours("A", ""), ours("B", ""));
    let (goes_on, taken) = (ours("S", ""), ours("R", "to=1;taken;"));
    let refused = ours("R", "to=1;cut;");
    for (written, open) in [
        ("", false),
        (&drawing, false),
        ("> ", false),
        (&drawn, true),
        ("typed", true),
        // A job's in the background.
        (ALTERNATE, false),
        (MAIN, true),
        ("\x1b[H\x1b[2J", true),
        (&drawing, false),
        (&drawn, true),
        (&start(), false),
        ("out\r\n", false),
        (&failed(), false),
        // The rest of an unfinished line is read elsewhere.
        (&prompt(), true),
        (&goes_on, false),
        ("more", false),
        (&goes_on, false),
        // An interrupt there.
        (&prompt(), true),
        (&refused, true),
        (&taken, false),
        ("line", false),
        // It ran nothing.
        (&prompt(), true),
        (&ours("S;x", ""), false),
        (&start(), false),
        // What a command reads is no line of the shell's.
        (&goes_on, false),
        (&failed(), false),
        // Its start was missed.
        (&drawn, true),
        // A command's was, and its end closes it all the same.
        (&failed(), false),
    ] {
        let facts = after(&mut terminal, written);
        assert_eq!(facts.prompt_is_open, open, "{written:?}");
    }
}

// The same line typed twice is two commands.
#[test]
fn the_command_that_runs_is_its_line_as_typed_and_its_block() {
    let mut terminal = marked();
    let typed = ours("C", "line=make%20-j8;");
    let first = after(&mut terminal, &[prompt(), typed.clone()].concat()).running;
    let line = CommandLine::Said(b"make -j8".to_vec().into());
    assert_eq!(first.as_ref().map(|runs| &runs.line), Some(&line));
    let again = after(&mut terminal, &[failed(), prompt(), typed].concat()).running;
    assert_eq!(again.as_ref().map(|runs| &runs.line), Some(&line));
    assert_ne!(again, first);
    let printed = format!("{again:?}");
    assert!(!printed.contains("make"), "{printed}");
}

#[test]
fn a_mark_that_was_missed_or_broken_leaves_the_fact_not_known() {
    let mut terminal = marked();
    let first = after(&mut terminal, &[moved("/a"), start(), failed()].concat());
    assert_eq!(how(&first), Some(FAILED));
    let not_from_the_root = after(&mut terminal, &moved("a"));
    assert_eq!(not_from_the_root.folder, None);

    let missed = after(&mut terminal, &[start(), prompt()].concat());
    assert_eq!(
        (&missed.running, how(&missed)),
        (&None, Some(End::NotKnown))
    );
    let known = after(&mut terminal, &[start(), failed()].concat());
    assert_eq!(how(&known), Some(FAILED));
    let by_a_start = after(&mut terminal, &[start(), start()].concat());
    assert_eq!(how(&by_a_start), Some(End::NotKnown));
    assert_eq!(by_a_start.running, runs(newest(&terminal, true)));
    let broken = after(&mut terminal, &ours("D;x", ""));
    assert_eq!(
        (&broken.running, how(&broken)),
        (&None, Some(End::NotKnown))
    );
    let with_none_running = after(&mut terminal, &failed());
    assert_eq!(with_none_running, broken, "nothing ended");
}

#[test]
fn a_command_that_ends_on_the_alternate_screen_runs_until_the_main_one_is_back() {
    let mut terminal = marked();
    let runs = after(&mut terminal, &[prompt(), start()].concat());
    let command = runs.running.as_ref().map(|running| running.block);
    assert!(command.is_some());
    assert_eq!(after(&mut terminal, ALTERNATE), runs);
    assert_eq!(after(&mut terminal, &failed()), runs);
    let back = after(&mut terminal, MAIN);
    assert_eq!(
        back,
        Facts {
            running: None,
            last_ended: has_failed(command),
            last_failed: command,
            ..runs
        }
    );
}

#[test]
fn a_pane_with_no_nonce_has_no_facts_whatever_is_written_in_it() {
    let mut plain = Terminal::new(SIZE, setup());
    let written = [moved("/a"), prompt(), start(), failed(), prompt()].concat();
    assert_eq!(after(&mut plain, &written), Facts::NONE);
    feed(&mut plain, &written);
    assert!(!plain.has_new_facts());
}

#[test]
fn facts_are_new_from_a_change_until_they_are_taken_and_output_is_none() {
    let mut terminal = marked();
    assert!(!terminal.has_new_facts());
    for change in [moved("/a"), prompt(), start(), failed(), moved("/b")] {
        feed(&mut terminal, &change);
        assert!(terminal.has_new_facts(), "{change:?}");
        feed(&mut terminal, "more\r\n");
        assert!(terminal.has_new_facts(), "{change:?}, not taken yet");
        let _taken = terminal.latest();
        assert!(!terminal.has_new_facts(), "{change:?}, taken");
        feed(&mut terminal, "more\r\n");
        assert!(!terminal.has_new_facts(), "output, after {change:?}");
    }
    feed(&mut terminal, &moved("/b"));
    assert!(!terminal.has_new_facts(), "the folder it was in");
    feed(&mut terminal, &[moved("/a"), moved("/b")].concat());
    assert!(!terminal.has_new_facts(), "there and back");
}

#[test]
fn a_branch_told_of_a_prompt_is_a_frame_and_a_fact_once_and_of_one_that_has_gone_is_neither() {
    let mut terminal = marked();
    let at_a_prompt = after(&mut terminal, &[moved("/a"), prompt()].concat());
    let first = at_a_prompt.prompt.expect("a prompt").block;
    let main: HiddenBytes = b"main".to_vec().into();
    let on_main = || BranchTold {
        prompt: first,
        folder: b"/a".to_vec().into(),
        branch: Some(main.clone()),
    };
    terminal.branch_is(on_main());
    assert!(terminal.has_new_facts());
    let told = terminal.latest();
    assert!(told.frame.is_some(), "its header says it");
    let branch = |facts: Facts| facts.prompt.and_then(|prompt| prompt.branch);
    assert_eq!(branch(told.facts), Some(main.clone()));
    terminal.branch_is(on_main());
    assert!(terminal.latest().frame.is_none(), "it had that one");

    let next = after(&mut terminal, &[start(), failed(), prompt()].concat());
    assert_eq!(branch(next), Some(main.clone()), "until it has its own");
    let _wiped = after(&mut terminal, "\x1bc");
    terminal.branch_is(on_main());
    assert!(terminal.latest().frame.is_none(), "it has gone");
}

// `false` twice: only which command it was tells the second from the first.
#[test]
fn a_command_that_ends_as_the_one_before_did_is_another_fact_though_no_take_saw_it_run() {
    let mut terminal = marked();
    let first = after(&mut terminal, &[start(), failed()].concat());
    feed(&mut terminal, &[start(), failed()].concat());
    assert!(terminal.has_new_facts());
    let second = terminal.latest().facts;
    let expected = Facts {
        last_ended: has_failed(newest(&terminal, true)),
        last_failed: newest(&terminal, true),
        ..first.clone()
    };
    assert_eq!(second, expected);
    assert_ne!(second, first);
}

// Typed ahead: both end between two takes.
#[test]
fn a_failure_and_then_a_success_in_one_take_are_both_said() {
    let mut terminal = marked();
    let well = ours("D;0", "");
    let both = after(&mut terminal, &[start(), failed(), start(), well].concat());
    let commands: Vec<BlockId> = terminal
        .blocks()
        .filter(|block| block.command().is_some())
        .map(|block| block.id())
        .collect();
    assert_eq!(both.last_failed, Some(commands[0]));
    let last = both.last_ended.map(|ended| (ended.block, ended.how));
    let ended_well = End::Known {
        exit_code: 0_i32,
        ran_for: None,
    };
    assert_eq!(last, Some((commands[1], ended_well)));
}

// The block of the one that ended goes past the budget meanwhile.
#[test]
fn a_flood_leaves_the_facts_as_they_were() {
    let mut terminal = Terminal::new(SIZE, setup().with_scrollback_lines(0).with_nonce(nonce()));
    let ran = [&prompt(), "\r\n", &start(), "1\r\n", &failed()].concat();
    let runs = after(&mut terminal, &[&ran, &prompt(), "\r\n", &start()].concat());
    assert_eq!(how(&runs), Some(FAILED));
    for _ in 0..100_u8 {
        feed(&mut terminal, "x\r\n");
        assert!(!terminal.has_new_facts());
    }
    assert_eq!(
        terminal.blocks().count(),
        2,
        "the prompt's and its command's"
    );
    assert_eq!(after(&mut terminal, "x"), runs);
}
