// How long a view takes to say what it shows of one line of a million
// characters, printed: a frame asks at every change, wherever the
// view is in the line. It reads a clock, so it is an example and no
// test.
//
//   cargo run -p flux-blocks --example view_time --release

use std::hint::black_box;
use std::time::{Duration, Instant};

use flux_blocks::Scrollback;
use flux_cells::Row;
use flux_math::{RowsTall, RowsUp};

const CHARACTERS: usize = 1_000_000;
const WIDTH: u16 = 118;
const SHOWN: usize = 41;
const VIEWS: u32 = 200;
// How far above the line's last row each view's top is.
const ABOVE: [f32; 3] = [41.0, 4_000.0, 8_000.0];

fn main() {
    let mut kept = Scrollback::new(10);
    let line = "the quick brown fox ".repeat(CHARACTERS / 20);
    kept.keep(&[Row::from(line.as_str())]);
    let column = kept.column(&[], WIDTH);
    let room = RowsTall::of_rows(SHOWN);
    let foot = column.top_of_last(RowsTall::ROW);
    for above in ABOVE {
        let Some(top) = column.moved(foot, RowsUp::new(above)) else {
            say(above, None);
            continue;
        };
        let began = Instant::now();
        for _ in 0..VIEWS {
            black_box(column.in_view(black_box(top), room));
        }
        say(above, Some(began.elapsed() / VIEWS));
    }
}

#[expect(
    clippy::print_stdout,
    reason = "an example run by hand, whose one result is the lines it prints"
)]
fn say(above: f32, took: Option<Duration>) {
    match took {
        Some(took) => println!("a view {above} rows above the line's last took {took:?}"),
        None => println!("no row is {above} rows above the line's last"),
    }
}
