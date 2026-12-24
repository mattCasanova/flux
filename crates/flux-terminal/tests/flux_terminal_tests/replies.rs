use flux_paneframe::{Replied, Reply};
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, ours};
use crate::strips::{feed, prompt};

fn sends(to: u32, said: &str) -> String {
    ours("R", &format!("to={to};last=5;{said};"))
}

const fn reply(to: u32, said: Replied) -> Reply {
    Reply {
        to: Some(to),
        last: Some(5),
        said,
    }
}

fn line(text: &str) -> Replied {
    Replied::Line(text.as_bytes().to_vec().into())
}

// Whether it is to anything sent is known to whoever sends, and to nobody
// here.
#[test]
fn a_reply_is_given_once_whoever_it_is_to() {
    let mut terminal = marked();
    feed(&mut terminal, &[prompt(), sends(7, "line=ls%3B")].concat());
    assert_eq!(terminal.latest().replies, [reply(7, line("ls;"))]);
    assert_eq!(terminal.latest().replies, []);
    feed(&mut terminal, "more");
    assert_eq!(terminal.latest().replies, []);
}

#[test]
fn all_that_came_between_two_takes_are_given_in_their_order() {
    let mut terminal = marked();
    let of_what = ours("R", "to=;last=;cut;");
    let sent = [
        sends(1, "line=typed"),
        sends(2, "line="),
        sends(3, "line-too-long"),
        sends(4, "taken"),
        sends(5, "cut"),
        of_what,
        sends(6, "not-at-a-prompt"),
    ];
    feed(&mut terminal, &sent.concat());
    let cut_short = Reply {
        to: None,
        last: None,
        said: Replied::Cut,
    };
    assert_eq!(
        terminal.latest().replies,
        [
            reply(1, line("typed")),
            reply(2, line("")),
            reply(3, Replied::LineTooLong),
            reply(4, Replied::Taken),
            reply(5, Replied::Cut),
            cut_short,
            reply(6, Replied::NotAtAPrompt),
        ]
    );
}

#[test]
fn one_that_is_broken_or_in_a_pane_with_no_nonce_is_none() {
    let whole = sends(1, "line=typed");
    let mut terminal = marked();
    feed(
        &mut terminal,
        &[whole.replace("typed", "tped"), sends(4, "line=%")].concat(),
    );
    assert_eq!(terminal.latest().replies, []);
    let mut plain = Terminal::new(SIZE, setup());
    feed(&mut plain, &whole);
    assert_eq!(plain.latest().replies, []);
}

// A pane nobody sees is woken for it, as for a fact, though it is none.
#[test]
fn it_is_news_until_it_is_taken_and_changes_no_fact_and_no_row() {
    let mut terminal = marked();
    feed(&mut terminal, &prompt());
    let before = terminal.latest();
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, &sends(1, "line=typed"));
    assert!(terminal.has_new_facts());
    let taken = terminal.latest();
    assert_eq!((taken.frame, taken.facts), (before.frame, before.facts));
    assert!(!terminal.has_new_facts());
}

#[test]
fn nothing_printed_holds_what_was_typed() {
    let mut terminal = marked();
    feed(&mut terminal, &sends(1, "line=secret"));
    let waiting = format!("{terminal:?}");
    let taken = format!("{:?}", terminal.latest());
    assert!(!waiting.contains("secret") && !taken.contains("secret"));
    assert!(taken.contains("Line(hidden, 6 bytes)"), "{taken}");
}
