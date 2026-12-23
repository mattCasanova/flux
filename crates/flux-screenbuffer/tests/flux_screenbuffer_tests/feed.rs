use flux_math::GridSize;
use flux_screenbuffer::{Happened, OscEnd, ScreenBuffer};
use flux_testlog::logged_by;
use log::Level;

use crate::helpers::{happened, osc, screen, text};

fn flux_lines(lines: &[flux_testlog::Line]) -> Vec<(Level, &str)> {
    lines
        .iter()
        .filter(|line| line.target.starts_with("flux_"))
        .map(|line| (line.level, line.text.as_str()))
        .collect()
}

#[test]
fn no_bytes_tell_nothing_and_change_nothing() {
    let mut screen = screen(10, 2);
    assert_eq!(happened(&mut screen, b""), []);
    assert_eq!(text(&screen), ["", ""]);
}

#[test]
fn a_feed_not_stepped_to_its_end_still_feeds_every_byte_and_is_an_error_in_the_log() {
    let mut screen = screen(20, 2);
    let (first, lines) = logged_by(|| {
        let mut feed = screen.feed(b"a\x1b]1\x07b\x1b]2\x07c\x1b[6nd");
        feed.step()
    });
    assert_eq!(first, Some(osc(b"1")));
    assert_eq!(text(&screen)[0], "abcd", "no byte is lost");
    assert_eq!(
        flux_lines(&lines),
        [(
            Level::Error,
            "a feed was let go with 11 bytes not yet fed: they are fed now, and the 2 things not yet told are told to nobody"
        )]
    );
}

#[test]
fn a_feed_never_stepped_feeds_every_byte_too() {
    let mut screen = screen(20, 2);
    let ((), lines) = logged_by(|| drop(screen.feed(b"abc")));
    assert_eq!(text(&screen)[0], "abc");
    assert_eq!(
        flux_lines(&lines),
        [(
            Level::Error,
            "a feed was let go with 3 bytes not yet fed: they are fed now, and the 0 things not yet told are told to nobody"
        )]
    );
}

#[test]
fn a_feed_stepped_to_its_end_says_nothing_and_gives_none_from_then_on() {
    let mut screen = screen(20, 2);
    let (after_the_end, lines) = logged_by(|| {
        let mut feed = screen.feed(b"a\x1b]1\x07b");
        assert_eq!(feed.step(), Some(osc(b"1")));
        assert_eq!(feed.step(), None);
        feed.step()
    });
    assert_eq!(after_the_end, None);
    assert_eq!(flux_lines(&lines), []);
}

#[test]
fn a_feed_says_how_much_is_left_and_nothing_of_what_was_fed() {
    let mut screen = screen(20, 2);
    let mut feed = screen.feed(b"secret\x1b]1\x07word");
    assert_eq!(feed.step(), Some(osc(b"1")));
    let shown = format!("{feed:?} {:?}", feed.screen());
    assert_eq!(feed.step(), None);
    assert!(
        !shown.contains("secret") && !shown.contains("word"),
        "{shown}"
    );
    assert!(shown.contains("unfed: 4"), "{shown}");
}

#[test]
fn what_happened_is_shown_by_its_kind_and_length_and_never_its_bytes() {
    let shown = format!(
        "{:?} {:?}",
        Happened::Osc {
            payload: b"133;E;rm secret".to_vec(),
            ended: OscEnd::St,
        },
        Happened::Replied(b"\x1b[5;9R".to_vec())
    );
    assert_eq!(shown, "Osc(15 bytes, ended by St) Replied(6 bytes)");
}

// A step of one, used only to make bytes: the same every run.
fn made_up(bytes: usize, seed: u64) -> Vec<u8> {
    // What a terminal's parser turns on, so sequences form often.
    const LIKELY: &[u8] =
        b"\x1b\x1b\x1b[]?;0123456789hlJKHmnctupPX\\\x07\x18\r\n\t abc\xe6\xbc\xa2\xcc\x81";
    let mut state = seed;
    (0..bytes)
        .map(|_| {
            state ^= state << 13_u32;
            state ^= state >> 7_u32;
            state ^= state << 17_u32;
            let pick = usize::try_from(state % 1024).expect("under 1024");
            if pick < 768 {
                LIKELY[pick % LIKELY.len()]
            } else {
                u8::try_from(pick - 768).expect("under 256")
            }
        })
        .collect()
}

// Bytes of no meaning, at the least size and at an ordinary one, fed
// whole and in pieces: the library must take any of them, and the
// two ways must agree.
#[test]
fn made_up_bytes_never_stop_the_screen_and_tell_the_same_whole_or_in_pieces() {
    for (columns, rows) in [(2, 1), (7, 3), (80, 24)] {
        for seed in 1..=8 {
            let bytes = made_up(20_000, seed);
            let size = GridSize { columns, rows };
            let mut whole = ScreenBuffer::new(size);
            let told_whole = happened(&mut whole, &bytes);
            let mut pieces = ScreenBuffer::new(size);
            let mut told_in_pieces = Vec::new();
            for piece in bytes.chunks(7) {
                told_in_pieces.extend(happened(&mut pieces, piece));
            }
            assert_eq!(told_whole, told_in_pieces, "{columns}x{rows}, seed {seed}");
            assert_eq!(text(&whole), text(&pieces), "{columns}x{rows}, seed {seed}");
            assert_eq!(whole.in_front(), pieces.in_front());
        }
    }
}
