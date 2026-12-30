// What a terminal's own work on what a program wrote costs, with no
// window, no PTY and no second thread: the bytes fed as a shell's
// reader feeds them, and a frame taken as often as whoever draws
// takes one. What a flood costs in the app is this and the drawing.
// Here the drawing is left out, so a change to the reading is
// counted alone, and to a part in a thousand. It reads a clock, so
// it is an example and no test. The instructions it ran are counted
// from outside (`scripts/perf-core.sh`).
//
//   cargo run -p flux-terminal --release --example feed_time -- \
//       FILE [BYTES_A_READ [READS_A_FRAME [LINES_KEPT]]]

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::Instant;

use flux_color::Color;
use flux_math::GridSize;
use flux_palette::Palette;
use flux_terminal::{Terminal, TerminalSetup};

// The grid of Flux's window in the tests it is compared in.
const SIZE: GridSize = GridSize {
    columns: 118,
    rows: 41,
};
// The most a read of a PTY gives on a Mac. Linux gives more, and
// what a read costs turns on how many rows it moves off the screen.
const BYTES_A_READ: usize = 1024;
// A frame for each mebibyte or so: about what a screen that draws
// sixty times a second takes of a flood.
const READS_A_FRAME: usize = 1024;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(file) = args.next() else {
        return usage("no file is named");
    };
    let (Some(bytes_a_read), Some(reads_a_frame), Ok(lines_kept)) = (
        count(args.next(), BYTES_A_READ),
        count(args.next(), READS_A_FRAME),
        args.next().map(|named| named.parse::<usize>()).transpose(),
    ) else {
        return usage("a count is not a whole number, or is nought");
    };
    let written = match fs::read(&file) {
        Ok(written) => as_a_pty_gives(&written),
        Err(error) => return usage(&format!("{file} could not be read: {error}")),
    };

    let setup = TerminalSetup::new(Palette::new(Color::WHITE, Color::BLACK));
    let setup = match lines_kept {
        Some(lines) => setup.with_scrollback_lines(lines),
        None => setup,
    };
    let mut terminal = Terminal::new(SIZE, setup);
    let began = Instant::now();
    let mut frames = 1_usize;
    for (nth, read) in written.chunks(bytes_a_read).enumerate() {
        // Nothing here asks the screen a question, and nobody is
        // there to be answered.
        drop(terminal.feed(read));
        if (nth + 1) % reads_a_frame == 0 {
            drop(terminal.latest());
            frames += 1;
        }
    }
    drop(terminal.latest());
    let took = began.elapsed();
    say(&format!(
        "{} bytes in reads of {bytes_a_read}, {frames} frames taken, {:.1} ms",
        written.len(),
        took.as_secs_f64() * 1_000.0_f64
    ));
    ExitCode::SUCCESS
}

// A file holds what a program wrote, and a terminal is fed what a PTY
// made of it: a carriage return before each line feed (`ONLCR`).
// Without it each line begins where the last ended, which is other
// work than a flood's and a third more of it.
fn as_a_pty_gives(written: &[u8]) -> Vec<u8> {
    let mut given = Vec::with_capacity(written.len() + written.len() / 8);
    for line in written.split_inclusive(|byte| *byte == b'\n') {
        match line.split_last() {
            Some((b'\n', before)) => {
                given.extend_from_slice(before);
                given.extend_from_slice(b"\r\n");
            }
            _ => given.extend_from_slice(line),
        }
    }
    given
}

// The count named, or the usual one where none is.
fn count(named: Option<String>, usual: usize) -> Option<usize> {
    match named {
        None => Some(usual),
        Some(named) => named.parse().ok().filter(|count| *count > 0),
    }
}

#[expect(
    clippy::print_stdout,
    reason = "an example run by hand, whose one result is the line it prints"
)]
fn say(line: &str) {
    println!("{line}");
}

#[expect(
    clippy::print_stderr,
    reason = "an example run by hand: what was wrong with how it was run"
)]
fn usage(wrong: &str) -> ExitCode {
    eprintln!("feed_time: {wrong}\nfeed_time FILE [BYTES_A_READ [READS_A_FRAME [LINES_KEPT]]]");
    ExitCode::FAILURE
}
