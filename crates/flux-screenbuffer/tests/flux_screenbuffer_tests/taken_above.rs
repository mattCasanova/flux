use flux_screenbuffer::{Cleared, Happened, Screen, ScreenBuffer};

use crate::helpers::{as_rows, happened, screen};
use crate::lifting::all_said;

// What takes the rows above the main screen out of reach at its last
// byte: an erase of them, a reset, and the alternate screen, behind
// which nothing is lifted. Rows are said to wait before that byte,
// so whoever lifts when told has them, however long before it they
// were lifted last.

const ERASE: &str = "\x1b[3J";
const RESET: &str = "\x1bc";
const TO_ALTERNATE: &str = "\x1b[?1049h";
const TAKERS: [(&str, Happened); 3] = [
    (ERASE, Happened::Cleared(Cleared::Scrollback)),
    (RESET, Happened::Reset),
    (TO_ALTERNATE, Happened::Switched(Screen::Alternate)),
];

// Every thing told of these parts, and the rows a lift gave each time
// rows were said to wait, as text.
fn told_and_lifted(screen: &mut ScreenBuffer, parts: &[&[u8]]) -> (Vec<Happened>, Vec<String>) {
    let (mut told, mut lifted) = (Vec::new(), Vec::new());
    for part in parts {
        let mut feed = screen.feed(part);
        while let Some(happened) = feed.step() {
            if happened == Happened::RowsGoNext {
                lifted.extend(
                    all_said(&as_rows(feed.lift()))
                        .into_iter()
                        .map(|(text, _)| text),
                );
            }
            told.push(happened);
        }
    }
    (told, lifted)
}

#[test]
fn rows_are_said_to_wait_before_the_byte_that_takes_them_however_the_bytes_are_split() {
    for (taker, takes) in TAKERS {
        let bytes = format!("1\r\n2\r\n3\r\n4{taker}");
        for at in 0..=bytes.len() {
            let mut screen = screen(5, 2);
            let parts: [&[u8]; 2] = bytes.as_bytes().split_at(at).into();
            let (told, lifted) = told_and_lifted(&mut screen, &parts);
            assert_eq!(
                told,
                [Happened::RowsGoNext, takes.clone()],
                "{taker:?} at {at}"
            );
            assert_eq!(lifted, ["1", "2"], "{taker:?} at {at}");
            assert_eq!(screen.lost(), 0, "{taker:?} at {at}");
        }
    }
}

#[test]
fn nothing_is_said_where_no_row_waits() {
    for (taker, takes) in TAKERS {
        let mut screen = screen(5, 2);
        let bytes = format!("1\r\n2{taker}");
        let (told, lifted) = told_and_lifted(&mut screen, &[bytes.as_bytes()]);
        assert_eq!((told, lifted), (vec![takes], vec![]), "{taker:?}");
    }
}

// The alternate screen keeps no row above it, and the main one's are
// out of reach behind it: those that could be lifted were, before it
// came in front.
#[test]
fn nothing_is_said_with_the_alternate_screen_in_front() {
    for (taker, takes) in [
        (ERASE, vec![Happened::Cleared(Cleared::Scrollback)]),
        (
            RESET,
            vec![Happened::Switched(Screen::Main), Happened::Reset],
        ),
        (TO_ALTERNATE, vec![]),
    ] {
        let mut screen = screen(5, 2);
        let before = format!("1\r\n2\r\n3{TO_ALTERNATE}");
        let (_told, before_it) = told_and_lifted(&mut screen, &[before.as_bytes()]);
        assert_eq!(before_it, ["1"]);
        let bytes = format!("a\r\nb\r\nc\r\nd{taker}");
        let (told, lifted) = told_and_lifted(&mut screen, &[bytes.as_bytes()]);
        assert_eq!((told, lifted), (takes, vec![]), "{taker:?}");
    }
}

#[test]
fn it_is_said_before_each_of_two_in_one_feed() {
    let mut screen = screen(5, 2);
    let bytes = format!("1\r\n2\r\n3{ERASE}\r\n4\r\n5{RESET}");
    let (told, lifted) = told_and_lifted(&mut screen, &[bytes.as_bytes()]);
    assert_eq!(
        told,
        [
            Happened::RowsGoNext,
            Happened::Cleared(Cleared::Scrollback),
            Happened::RowsGoNext,
            Happened::Reset,
        ]
    );
    assert_eq!(lifted, ["1", "2", "3"]);
}

// A lift takes no row of the line that goes on onto the screen: those
// are said to wait once all the same, and go with the byte.
#[test]
fn it_is_said_once_where_a_lift_takes_none_of_them_and_to_one_who_does_not_lift() {
    for (taker, takes) in TAKERS {
        let bytes = format!("a line of four rows{taker}");
        let mut lifts = screen(5, 2);
        let (told, lifted) = told_and_lifted(&mut lifts, &[bytes.as_bytes()]);
        assert_eq!(told, [Happened::RowsGoNext, takes.clone()], "{taker:?}");
        assert_eq!(lifted, Vec::<String>::new(), "{taker:?}");

        let mut never = screen(5, 2);
        let unheeded = happened(&mut never, bytes.as_bytes());
        assert_eq!(unheeded, [Happened::RowsGoNext, takes], "{taker:?}");
        // Erased, or behind the other screen: none went past the bound.
        assert_eq!(never.lost(), 0, "{taker:?}");
    }
}
