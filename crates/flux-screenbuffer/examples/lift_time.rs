// How long a lift of every row the screen keeps takes, printed: the
// one cost of a lift that grows with what waits, the copy of each
// cell. It reads a clock, so it is an example and no test.
//
//   cargo run -p flux-screenbuffer --example lift_time
//   cargo run -p flux-screenbuffer --example lift_time --release

use std::time::{Duration, Instant};

use flux_math::GridSize;
use flux_screenbuffer::ScreenBuffer;

const SIZE: GridSize = GridSize {
    columns: 80,
    rows: 24,
};
// More lines than any bound the screen will have, each a full row.
const LINES: usize = 3_000;
const RUNS: usize = 5;

fn main() {
    for _ in 0..RUNS {
        let mut screen = ScreenBuffer::new(SIZE);
        let line = "0123456789".repeat(usize::from(SIZE.columns) / 10);
        let written = vec![line; LINES].join("\r\n");
        let mut feed = screen.feed(written.as_bytes());
        while feed.step().is_some() {}
        drop(feed);
        let began = Instant::now();
        let rows = screen.lift();
        say(rows.len(), began.elapsed());
    }
}

#[expect(
    clippy::print_stdout,
    reason = "an example run by hand, whose one result is the line it prints"
)]
fn say(rows: usize, took: Duration) {
    println!(
        "a lift of {rows} rows of {} columns took {took:?}",
        SIZE.columns
    );
}
