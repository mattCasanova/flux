// Test 1b of the core's plan: the core's parser stops where Flux's
// own reader stops, and finds what it finds, on the same bytes. It
// is here while both are: the reader goes, and what it found on
// these bytes is kept as a tape (`tests/…/tape.rs`).

use std::fmt::Write as _;

use flux_core_parser::{Found as CoreFound, Parser, Sink};

use crate::finder::{Finder, Found, Pushes};
use crate::happened::OscEnd;

const SEEDS: u64 = 30_000;
const TAPED: u64 = 1_500;

struct Seeded(u64);

impl Seeded {
    fn next(&mut self, under: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(under).expect("a small bound"))
            .expect("under a small bound")
    }
}

const PIECES: &[&[u8]] = &[
    b"\x1b[",
    b"\x1b[",
    b"\x1b]",
    b"\x1b",
    b"\x1bP",
    b"\x1b_",
    b"\x1b\\",
    b"\x07",
    b"\x18",
    b"?",
    b">",
    b"=",
    b" ",
    b"$",
    b";",
    b";",
    b":",
    b"0",
    b"1",
    b"2",
    b"3",
    b"22",
    b"23",
    b"24",
    b"27",
    b"47",
    b"1047",
    b"1049",
    b"2026",
    b"133",
    b"9",
    b"65535",
    b"99999",
    b"A",
    b"J",
    b"J",
    b"m",
    b"m",
    b"h",
    b"l",
    b"S",
    b"M",
    b"b",
    b"c",
    b"n",
    b"p",
    b"t",
    b"u",
    b"q",
    b"H",
    b"K",
    b"Z",
    b"7",
    b"8",
    b"\r",
    b"\n",
    b"\r\n",
    b"x",
    b"ab",
    b"\xc3\xa9",
    b"\x1b[A",
    b"\x1b[0m",
    b"\x1b[27m",
    b"\x1b[24m",
    b"\x1b[J",
    b"\x1b[0;27;24m",
    b"\x1b[2J",
    b"\x1b[3J",
    b"\x1b[?1049h",
    b"\x1b[?2026l",
    b"\x1b[?3h",
    b"\x1bc",
    b"\x1b]133;A\x07",
    b"\x1b]2;title\x1b\\",
    b"\x1b]0;a;b;c\x07",
    b"\x1b[>q",
    b"\x1b[>0q",
    b"\x1b[6n",
    b"\x1b[23t",
    b"\x1b[5S",
    b"\x1b[9b",
    b"\x1b[?25h",
    b"\x9b",
    b"\x9d",
    b"\x9c",
    b"\xc2\x9b",
    b"\xff",
    b"\xe2\x94",
    b"\x80",
];

fn made(seed: u64) -> Vec<u8> {
    let mut seeded = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let pieces = 4 + seeded.next(36);
    let mut bytes = Vec::new();
    for _ in 0..pieces {
        let piece = PIECES.get(seeded.next(PIECES.len())).expect("in the list");
        bytes.extend_from_slice(piece);
    }
    if seed.is_multiple_of(97) {
        let mut many = b"\x1b]".to_vec();
        for _ in 0..(14 + seeded.next(5)) {
            many.extend_from_slice(b"p;");
        }
        many.extend_from_slice(b"\x07");
        bytes.extend_from_slice(&many);
    }
    bytes
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        write!(text, "{byte:02x}").expect("a string takes what is written to it");
    }
    text
}

fn pushes(pushes: Pushes) -> String {
    format!("{pushes:?}")
}

fn old(found: &Found) -> String {
    match found {
        Found::Osc { payload, ended } => format!("Osc({ended:?},{})", hex(payload)),
        Found::OscNotWhole(why) => format!("OscNotWhole({why:?})"),
        Found::Cleared(what) => format!("Cleared({what:?})"),
        Found::Reset => "Reset".to_owned(),
        Found::ScreenAsked => "ScreenAsked".to_owned(),
        Found::Batch(batch) => format!("Batch({batch:?})"),
        Found::MayAnswer => "MayAnswer".to_owned(),
        Found::MayPush(rows) => format!("MayPush({})", pushes(*rows)),
        Found::ErasedBelow(None) => "ErasedBelow(None)".to_owned(),
        Found::ErasedBelow(Some(draw)) => {
            format!("ErasedBelow({},{})", draw.up, draw.under_a_line)
        }
        Found::Up => "Up".to_owned(),
        Found::AskedItsName => "AskedItsName".to_owned(),
    }
}

fn new(found: &CoreFound, parser: &Parser) -> String {
    match found {
        CoreFound::Osc(ended) => {
            let parts: Vec<&[u8]> = parser.osc().parts().collect();
            let ended = match ended {
                flux_core_parser::OscEnd::Bell => OscEnd::Bell,
                flux_core_parser::OscEnd::St => OscEnd::St,
            };
            format!("Osc({ended:?},{})", hex(&parts.join(&b';')))
        }
        CoreFound::OscNotWhole(why) => format!("OscNotWhole({why:?})"),
        CoreFound::Cleared(what) => format!("Cleared({what:?})"),
        CoreFound::Reset => "Reset".to_owned(),
        CoreFound::ScreenAsked => "ScreenAsked".to_owned(),
        CoreFound::Batch(batch) => format!("Batch({batch:?})"),
        CoreFound::MayAnswer => "MayAnswer".to_owned(),
        CoreFound::MayPush(rows) => format!("MayPush({rows:?})"),
        CoreFound::ErasedBelow(None) => "ErasedBelow(None)".to_owned(),
        CoreFound::ErasedBelow(Some(draw)) => {
            format!("ErasedBelow({},{})", draw.up, draw.under_a_line)
        }
        CoreFound::Up => "Up".to_owned(),
        CoreFound::AskedItsName => "AskedItsName".to_owned(),
    }
}

fn by_the_finder(bytes: &[u8], a_read: usize) -> String {
    let mut finder = Finder::default();
    let mut stops = Vec::new();
    let mut at = 0;
    for read in bytes.chunks(a_read) {
        let mut rest = read;
        while !rest.is_empty() {
            let mut found = Vec::new();
            let took = finder.read(rest, &mut found);
            assert!(took > 0 && took <= rest.len());
            at += took;
            if !found.is_empty() {
                let found: Vec<String> = found.iter().map(old).collect();
                stops.push(format!("{at}:{}", found.join("|")));
            }
            rest = rest.get(took..).expect("no more than it was handed");
        }
    }
    format!("{} rang={}", stops.join(";"), finder.rang())
}

struct Nobody;

impl Sink for Nobody {}

fn by_the_parser(bytes: &[u8], a_read: usize) -> String {
    let mut parser = Parser::new();
    let mut stops = Vec::new();
    let mut at = 0;
    for read in bytes.chunks(a_read) {
        let mut rest = read;
        while !rest.is_empty() {
            let step = parser
                .next(rest, &mut Nobody)
                .expect("each stop is applied");
            assert!(step.read > 0 && step.read <= rest.len());
            at += step.read;
            if step.stopped {
                let found: Vec<String> =
                    parser.found().iter().map(|one| new(one, &parser)).collect();
                stops.push(format!("{at}:{}", found.join("|")));
                parser.apply(&mut Nobody);
            }
            rest = rest.get(step.read..).expect("no more than it was handed");
        }
    }
    format!("{} rang={}", stops.join(";"), parser.rang())
}

// The finder is handed the bytes in one read. Cut into reads its
// machine (`vte` 0.15.0) loses the byte after a character a read
// cut in two: seed 4220 at reads of 3 loses a bell so. The core's
// parser does not, and is held at every cut to the finder's reading
// of the whole.
#[test]
fn the_cores_parser_stops_where_the_finder_stops_and_finds_what_it_finds() {
    let mut stops = 0_usize;
    for seed in 0..SEEDS {
        let bytes = made(seed);
        let whole = by_the_finder(&bytes, bytes.len().max(1));
        stops += whole.matches(':').count();
        for a_read in [bytes.len().max(1), 1, 3, 7] {
            assert_eq!(
                by_the_parser(&bytes, a_read),
                whole,
                "seed {seed}, reads of {a_read}: {}",
                hex(&bytes)
            );
        }
    }
    assert!(stops > 100_000, "only {stops} stops were compared");
}

// Prints the tape. Run with `--ignored --nocapture`.
#[test]
#[ignore = "it writes the tape that is kept when the finder goes"]
fn the_tape() {
    for seed in 0..TAPED {
        let bytes = made(seed);
        println!(
            "TAPE {}\t{}",
            hex(&bytes),
            by_the_finder(&bytes, bytes.len().max(1))
        );
    }
}
