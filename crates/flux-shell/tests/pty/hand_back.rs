// What lay on the shell's line, asked for and given.

use flux_paneframe::{Replied, Reply};
use flux_shell::{hand_back_bytes, submit_bytes};

use crate::running::{PLAIN, Zsh};

fn runs(zsh: &mut Zsh, line: &str) {
    let marks = zsh.moments.len();
    zsh.send(submit_bytes(0, line.as_bytes(), None));
    zsh.until("its start", |zsh| zsh.moments.len() > marks + 1);
    zsh.moments.remove(marks);
    let _taken = zsh.pane.latest();
}

#[test]
fn what_was_typed_while_a_command_ran_is_handed_back_and_gone_from_the_line() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    runs(&mut zsh, "sleep 0.3");
    zsh.send("caf\u{e9} 'x;%");
    zsh.until_prompts(2);
    zsh.ask(41);
    assert_eq!(zsh.told_since(7), ["R 41 line caf\u{e9} 'x;%"]);
    let back = zsh.last(|_| true);
    assert_eq!(back.up_to_the_cursor(), "", "gone before the mark comes");
    assert_eq!(back.screen[back.row], "");
    let given = zsh.pane.latest().replies;
    let said = Replied::Line("caf\u{e9} 'x;%".as_bytes().to_vec().into());
    assert_eq!(
        given,
        [Reply {
            to: Some(41),
            last: Some(0),
            said
        }]
    );
    assert_eq!(zsh.pane.latest().replies, [], "once");
    // Nothing is left of it for the next line, nor for the one after.
    zsh.submit("true");
    zsh.ask(42);
    assert_eq!(zsh.told_since(8), ["C true", "D 0", "A", "B", "R 42 line "]);
}

#[test]
fn an_enter_typed_ahead_still_runs_and_only_what_came_after_it_is_handed_back() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    runs(&mut zsh, "sleep 0.3");
    zsh.send("print ran\rmore");
    zsh.until_prompts(2);
    zsh.ask(1);
    assert_eq!(
        zsh.told_since(3),
        [
            "C sleep 0.3",
            "D 0",
            "A",
            "B",
            "C print ran",
            "D 0",
            "A",
            "B",
            "R 1 line more"
        ]
    );
}

#[test]
fn several_lines_pasted_and_what_zsh_itself_puts_there_are_handed_back() {
    let Some(mut zsh) = Zsh::at_a_prompt(&format!("{PLAIN}setopt hist_verify\n")) else {
        return;
    };
    zsh.ask(1);
    zsh.paste("one\n\ttwo\n");
    zsh.ask(2);
    zsh.submit("print -z 'put there'");
    zsh.ask(3);
    zsh.submit("print hello");
    zsh.submit("!! you");
    zsh.ask(4);
    let back: Vec<String> = zsh
        .told()
        .into_iter()
        .filter(|word| word.starts_with('R'))
        .collect();
    assert_eq!(
        back,
        [
            "R 1 line ",
            "R 2 line one\n\ttwo\n",
            "R 3 line put there",
            "R 4 line print hello you"
        ]
    );
    assert_eq!(
        zsh.told()
            .iter()
            .filter(|word| **word == "C print hello you")
            .count(),
        0
    );
}

// By the number of the first ask whose answer has not come: what was
// handed back before that is in the box already.
#[test]
fn a_submit_that_says_an_answer_has_not_come_has_what_was_handed_back_in_front() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (awaited, ran) in [
        (None, "C true"),
        (Some(1), "C : ab cd true"),
        (Some(2), "C  cd true"),
        (Some(3), "C true"),
    ] {
        zsh.send(": ab");
        zsh.ask(1);
        zsh.send(" cd ");
        let count = zsh.moments.len();
        // In one write, as where Enter comes before the answer does.
        let line = submit_bytes(3, b"true", awaited);
        let prompts = zsh.prompts();
        zsh.send([hand_back_bytes(2, Some(1)), line].concat());
        zsh.until_prompts(prompts + 1);
        let told = zsh.told_since(count);
        assert_eq!(
            told[..3],
            ["R 2 line : ab cd ", "R 3 taken", ran],
            "{awaited:?}"
        );
        // It is let go by the submit.
        zsh.send(submit_bytes(4, b"false", awaited));
        zsh.until_prompts(prompts + 2);
        assert_eq!(zsh.told_since(count + told.len())[1], "C false");
        zsh.moments.clear();
    }
}

// So that one whose reply was broken on its way is not lost.
#[test]
fn what_was_handed_back_is_given_again_at_any_prompt_until_a_later_ask_is_named() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.send("ab");
    zsh.ask(1);
    // Sent as its reply comes, which is as zsh goes back to waiting
    // for a key: where it loses one (`interrupt`).
    zsh.interrupt();
    for (typed, number, awaited, said) in [
        ("", 2, Some(1), "R 2 line ab"),
        ("cd", 3, Some(1), "R 3 line abcd"),
        ("", 4, Some(1), "R 4 line abcd"),
        ("e", 5, Some(3), "R 5 line cde"),
        ("", 6, Some(4), "R 6 line e"),
        ("", 7, None, "R 7 line "),
        ("", 8, Some(1), "R 8 line "),
    ] {
        zsh.send(typed);
        zsh.send(hand_back_bytes(number, awaited));
        zsh.until_replied(number);
        assert_eq!(zsh.told().last().map(String::as_str), Some(said));
    }
}

#[test]
fn a_submit_that_names_an_ask_that_was_cut_has_what_lay_there_in_front() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    let count = zsh.moments.len();
    let ask = hand_back_bytes(1, None);
    let cut = ask.strip_suffix(b"3\x1b[201~").expect("a count and an end");
    zsh.send([b": lay ", cut, &submit_bytes(2, b"there", Some(1))].concat());
    zsh.until_prompts(2);
    assert_eq!(
        zsh.told_since(count)[..3],
        ["R 1 cut", "R 2 taken", "C : lay there"]
    );
}

#[test]
fn typing_asks_and_submits_are_taken_in_the_order_they_were_sent() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.send(
        [
            b": a".to_vec(),
            hand_back_bytes(1, None),
            b"lost".to_vec(),
            submit_bytes(5, b"b", Some(1)),
            b"after".to_vec(),
        ]
        .concat(),
    );
    zsh.until_prompts(2);
    zsh.ask(2);
    assert_eq!(
        zsh.told_since(3),
        [
            "R 1 line : a",
            "R 5 taken",
            "C : ab",
            "D 0",
            "A",
            "B",
            "R 2 line after"
        ]
    );
}

#[test]
fn a_line_too_long_for_a_mark_is_said_to_be_and_stays_until_a_submit() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    for (length, back) in [(65_536_u32, false), (65_537, true)] {
        zsh.submit(&format!("print -z -- ${{(l:{length}::x:)}}"));
        zsh.ask(1);
        assert_eq!(zsh.told().pop().as_deref() == Some("R 1 too long"), back);
        zsh.moments.clear();
        // Still there, or not: asked again, it says the same or nothing.
        zsh.ask(2);
        let again = if back { "R 2 too long" } else { "R 2 line " };
        assert_eq!(zsh.told(), [again]);
        zsh.submit("true");
        assert_eq!(zsh.told()[1], "C true");
    }
}

// It lies there still at the second ask, and is no other line.
#[test]
fn a_line_too_long_that_is_asked_for_twice_is_in_front_once() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.submit("print -z -- \": ${(l:65600::x:)}\"");
    let count = zsh.moments.len();
    let submit = submit_bytes(3, b" $(print -n once >> said)", Some(1));
    zsh.send(
        [
            hand_back_bytes(1, None),
            hand_back_bytes(2, Some(1)),
            submit,
        ]
        .concat(),
    );
    let prompts = zsh.prompts();
    zsh.until_prompts(prompts + 1);
    let told = ["R 1 too long", "R 2 too long", "R 3 taken", "C too long"];
    assert_eq!(zsh.told_since(count)[..4], told);
    zsh.submit("print -n ${#history[$((HISTCMD-1))]} > length");
    let once = 65_602 + " $(print -n once >> said)".len();
    assert_eq!(zsh.read_home("length"), once.to_string());
}

// A limit: the terminal shows what it is sent while a program runs, before
// anyone reads it.
#[test]
fn an_ask_that_comes_while_a_command_runs_is_shown_there_and_answered_at_the_next_prompt() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    runs(&mut zsh, "sleep 0.3");
    zsh.ask(1);
    assert_eq!(
        zsh.told_since(3),
        ["C sleep 0.3", "D 0", "A", "B", "R 1 line "]
    );
    let ran = zsh.pane.blocks().find(|block| block.command().is_some());
    let shown = ran.and_then(|block| block.lines().next().map(|line| line.text().to_owned()));
    assert_eq!(shown.as_deref(), Some("^[[=133;2~1;;3^[[201~"));
}
