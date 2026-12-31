use std::fmt::Write as _;

use flux_core_parser::{Found, Parser, Sink};

// What Flux's own reader of stops found, written down before it was
// taken out (`finder.rs`, last at `a2424ff0`): 1,500 runs of bytes
// that lean on what it stopped for, each with where it stopped and
// what it found there, and how many bells it counted. The core's
// parser is held to it at every size of read. The reader was handed
// each run whole: cut into reads, its machine lost a byte.
const TAPE: &str = include_str!("tapes/finder.txt");

struct Nobody;

impl Sink for Nobody {}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        write!(text, "{byte:02x}").expect("a string takes what is written to it");
    }
    text
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| {
            let pair = text.get(at..at + 2).expect("two digits a byte");
            u8::from_str_radix(pair, 16).expect("a byte in hex")
        })
        .collect()
}

fn said(found: &Found, parser: &Parser) -> String {
    match found {
        Found::Osc(ended) => {
            let parts: Vec<&[u8]> = parser.osc().parts().collect();
            format!("Osc({ended:?},{})", hex(&parts.join(&b';')))
        }
        Found::OscNotWhole(why) => format!("OscNotWhole({why:?})"),
        Found::Cleared(what) => format!("Cleared({what:?})"),
        Found::Reset => "Reset".to_owned(),
        Found::ScreenAsked => "ScreenAsked".to_owned(),
        Found::Batch(batch) => format!("Batch({batch:?})"),
        Found::MayAnswer => "MayAnswer".to_owned(),
        Found::MayPush(rows) => format!("MayPush({rows:?})"),
        Found::ErasedBelow(None) => "ErasedBelow(None)".to_owned(),
        Found::ErasedBelow(Some(draw)) => {
            format!("ErasedBelow({},{})", draw.up, draw.under_a_line)
        }
        Found::Up => "Up".to_owned(),
        Found::AskedItsName => "AskedItsName".to_owned(),
    }
}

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
                let found: Vec<String> = parser
                    .found()
                    .iter()
                    .map(|one| said(one, &parser))
                    .collect();
                stops.push(format!("{at}:{}", found.join("|")));
                parser.apply(&mut Nobody);
            }
            rest = rest.get(step.read..).expect("no more than it was handed");
        }
    }
    format!("{} rang={}", stops.join(";"), parser.rang())
}

#[test]
fn the_parser_stops_where_flux_s_own_reader_stopped_and_finds_what_it_found() {
    let mut runs = 0_usize;
    let mut stops = 0_usize;
    for line in TAPE.lines() {
        let (written, found) = line.split_once('\t').expect("bytes, a tab, what was found");
        let bytes = unhex(written);
        runs += 1;
        stops += found.matches(':').count();
        for a_read in [bytes.len().max(1), 1, 2, 3, 7, 64] {
            assert_eq!(
                by_the_parser(&bytes, a_read),
                found,
                "reads of {a_read}: {written}"
            );
        }
    }
    assert_eq!(runs, 1_500);
    assert!(stops > 5_000, "only {stops} stops on the tape");
}
