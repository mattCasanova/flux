use flux_screenbuffer::{Happened, NotWhole};

use crate::helpers::{happened, one, osc, osc_st, screen, set, text, told};

#[test]
fn an_osc_says_whether_a_bell_or_st_ended_it_and_gives_the_same_payload_for_both() {
    let mut screen = screen(20, 2);
    assert_eq!(
        happened(&mut screen, b"\x1b]133;D;0\x07"),
        [osc(b"133;D;0")]
    );
    assert_eq!(
        happened(&mut screen, b"\x1b]133;D;0\x1b\\"),
        [osc_st(b"133;D;0")]
    );
    assert_ne!(osc(b"133;D;0"), osc_st(b"133;D;0"));
}

// The parser ends an OSC at the escape of `ESC \`, so that is where
// it is told. The `\` that follows changes nothing on the screen.
#[test]
fn an_osc_ended_by_st_is_told_before_what_follows_it_reaches_the_screen() {
    let mut screen = screen(20, 2);
    let (told, row) = one(&mut screen, b"a\x1b]9;words\x1b\\b");
    assert_eq!(told, osc_st(b"9;words"));
    assert_eq!(row, "a");
    assert_eq!(text(&screen)[0], "ab", "and the `\\` draws nothing");
}

#[test]
fn an_osc_is_told_whether_or_not_the_library_knows_it() {
    let mut screen = screen(40, 2);
    let bytes = b"\x1b]2;a title\x07\x1b]7;file://host/tmp\x07\x1b]133;A\x07\x1b]1337;X=1\x07\x1b]99999;?\x07";
    assert_eq!(
        happened(&mut screen, bytes),
        [
            osc(b"2;a title"),
            set("a title"),
            osc(b"7;file://host/tmp"),
            osc(b"133;A"),
            osc(b"1337;X=1"),
            osc(b"99999;?"),
        ]
    );
}

#[test]
fn an_osc_keeps_every_semicolon_and_reads_nothing_into_its_payload() {
    let mut screen = screen(20, 2);
    assert_eq!(
        happened(&mut screen, b"\x1b];;a;;\x07\x1b]\x07\x1b]no number\x07"),
        [osc(b";;a;;"), osc(b""), osc(b"no number")]
    );
}

#[test]
fn bytes_that_are_not_utf8_are_told_as_they_came() {
    let mut screen = screen(20, 2);
    let (told, row) = one(&mut screen, b"a\x1b]9;\xff\xfe\x80\xc3\x07b");
    assert_eq!(told, osc(b"9;\xff\xfe\x80\xc3"));
    assert_eq!(row, "a");
}

// The payload is the parser's and not the bytes as sent: a line
// feed or a tab in a title is gone from it, and so is every other
// control character but the three that end an OSC.
#[test]
fn a_control_character_inside_an_osc_is_left_out_of_its_payload() {
    let mut screen = screen(20, 2);
    assert_eq!(
        happened(&mut screen, b"\x1b]2;a\nb\tc\rd\x00e\x08f\x1fg\x07"),
        [osc(b"2;abcdefg"), set("abcdefg")]
    );
    assert_eq!(text(&screen), ["", ""], "and none of them moved the cursor");
}

#[test]
fn a_delete_inside_an_osc_is_kept_in_its_payload() {
    let mut screen = screen(20, 2);
    assert_eq!(
        happened(&mut screen, b"\x1b]2;a\x7fb\x07"),
        [osc(b"2;a\x7fb"), set("a\x7fb")]
    );
}

// The parser dispatches an OSC that a cancel, a substitute or an
// escape that begins something else cut short, and says only that
// no bell ended it: so it is told as one ended by ST is, with what
// came before the cut. Nothing tells it from a whole one.
#[test]
fn an_osc_cut_short_is_told_as_if_it_were_whole_and_ended_by_st() {
    let cuts: [(&[u8], &str); 3] = [
        (b"a\x1b]133;C;ls\x18b", "a cancel"),
        (b"a\x1b]133;C;ls\x1ab", "a substitute"),
        (b"a\x1b]133;C;ls\x1b[1mb", "an escape that begins a CSI"),
    ];
    for (bytes, cut_by) in cuts {
        let mut screen = screen(20, 2);
        let (told, row) = one(&mut screen, bytes);
        assert_eq!(told, osc_st(b"133;C;ls"), "{cut_by}");
        assert_eq!(row, "a", "{cut_by}");
        assert_eq!(text(&screen)[0], "ab", "{cut_by}");
    }
}

// Two mebibytes, the most told. Written here and not read from the
// crate, so a change to the bound fails this.
const MOST: usize = 2 * 1024 * 1024;

fn osc_of(payload: usize) -> Vec<u8> {
    let mut bytes = b"a\x1b]".to_vec();
    bytes.extend(std::iter::repeat_n(b'x', payload));
    bytes.extend(b"\x07b");
    bytes
}

#[test]
fn an_osc_of_the_most_bytes_is_told_whole() {
    let mut screen = screen(20, 2);
    let (told, row) = one(&mut screen, &osc_of(MOST));
    assert_eq!(told, osc(&vec![b'x'; MOST]));
    assert_eq!(row, "a");
}

#[test]
fn an_osc_one_byte_past_the_most_is_told_of_once_with_none_of_its_bytes() {
    let mut screen = screen(20, 2);
    let (told, row) = one(&mut screen, &osc_of(MOST + 1));
    assert_eq!(told, Happened::OscNotWhole(NotWhole::TooLong));
    assert_eq!(row, "a", "at its last byte, as any other");
    assert_eq!(text(&screen)[0], "ab", "and the screen goes on after it");
}

// Parts that each differ, some empty, so one put back in the wrong
// place or with a `;` too few is seen.
fn parts(count: usize) -> Vec<u8> {
    let parts: Vec<String> = (0..count)
        .map(|part| {
            if part % 4 == 3 {
                String::new()
            } else {
                format!("p{part}")
            }
        })
        .collect();
    parts.join(";").into_bytes()
}

fn osc_of_parts(count: usize) -> Vec<u8> {
    let mut bytes = b"\x1b]".to_vec();
    bytes.extend(parts(count));
    bytes.push(0x07);
    bytes
}

#[test]
fn an_osc_of_fifteen_parts_is_told_whole_and_joined_exactly_as_it_was_sent() {
    let mut screen = screen(20, 2);
    assert_eq!(
        parts(15),
        b"p0;p1;p2;;p4;p5;p6;;p8;p9;p10;;p12;p13;p14",
        "the parts sent"
    );
    assert_eq!(happened(&mut screen, &osc_of_parts(15)), [osc(&parts(15))]);
}

// The parser keeps sixteen parts and drops what follows with no
// word, so an OSC that comes with sixteen cannot be told from a
// longer one.
#[test]
fn an_osc_of_sixteen_parts_or_more_is_refused_and_not_told_cut_short() {
    let mut screen = screen(20, 2);
    for count in [16, 17, 40] {
        assert_eq!(
            happened(&mut screen, &osc_of_parts(count)),
            [Happened::OscNotWhole(NotWhole::TooManyParts)],
            "{count} parts"
        );
    }
}

#[test]
fn text_between_oscs_is_no_part_of_either() {
    let mut screen = screen(20, 2);
    let all = told(&mut screen, b"\x1b]1;a\x07mid\x1b]2;b\x07");
    assert_eq!(all[0].happened, osc(b"1;a"));
    assert_eq!(all[0].rows[0], "");
    assert_eq!(all[1].happened, osc(b"2;b"));
    assert_eq!(all[1].rows[0], "mid");
}
