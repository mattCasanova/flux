// How long a Tab takes in a folder of ten thousand, printed: the listing, on
// its own thread, then what fits, on the thread that draws, and a line of
// 64 KiB read to its end. It reads a clock, so it is an example and no test,
// and lists a folder it makes and removes.
//
//   cargo run -p flux-lookup --example tab_time --release

use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use flux_complete::{Around, Look, asked};
use flux_lookup::{LookupWorker, list};
use flux_testdir::Scratch;

const ENTRIES: usize = 10_000;
const LINE_BYTES: usize = 64 * 1024;
const RUNS: usize = 3;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = Scratch::new("tab-time");
    for number in 0..ENTRIES {
        // A name in ten has an accent, which costs the most to compare.
        let accent = if number % 10 == 0 { "é" } else { "e" };
        let name = format!("a file of som{accent} length {number}.txt");
        fs::write(folder.path().join(name), "")?;
    }
    let around = Around {
        home: None,
        panes: Some(folder.path().to_path_buf()),
        hidden_too: false,
    };
    let (tell, told) = channel();
    let mut worker = LookupWorker::start(move |place: PathBuf| {
        // Nobody hears once this has ended.
        let _gone = tell.send(list(&place));
    });
    let words = "a word and \"another\" ".repeat(LINE_BYTES / 21);
    for _ in 0..RUNS {
        let at_a_file = asked("ls a", 4, &around)?;
        let Look::Folder(place) = at_a_file.look().clone() else {
            return Err("a path has a folder".into());
        };
        let began = Instant::now();
        worker.ask(place, began);
        let listing = told.recv()??;
        say("the listing", began.elapsed());

        let began_to_fit = Instant::now();
        let fits = at_a_file.fits(&listing.found);
        let edit = fits.and_then(|fits| at_a_file.at_once(&fits));
        say("what fits", began_to_fit.elapsed());
        black_box(edit);

        let began_to_read = Instant::now();
        black_box(asked(&words, words.len(), &around)?);
        say("a line of 64 KiB", began_to_read.elapsed());
    }
    Ok(())
}

#[expect(
    clippy::print_stdout,
    reason = "an example run by hand, whose one result is the lines it prints"
)]
fn say(what: &str, took: Duration) {
    println!("{what} took {took:?}");
}
