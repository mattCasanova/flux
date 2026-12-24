use std::time::Duration;

use flux_input::{Input, Wheel};
use flux_keys::Action;
use flux_marks::Nonce;
use flux_math::Point;

use crate::Step;

// Panes with a command's header above each prompt: made-up sessions, as
// a shell with Flux's marks writes them. Each scene is there twice, with
// the default settings' lines and with lines three times the text's size
// apart.
pub(crate) const HEADER: &str = "header";
pub(crate) const RUNNING: &str = "header-running";
pub(crate) const SCROLLED: &str = "header-scrolled";
pub(crate) const PANES: &str = "header-panes";
pub(crate) const TALL: &str = "-tall";
pub(crate) const SCENES: [&str; 4] = [HEADER, RUNNING, SCROLLED, PANES];

// How long the command of the running scene has, by the time it is drawn.
pub(crate) const RUNS_FOR: Duration = Duration::from_secs(72);
const HEADER_HEIGHT: f32 = 22.0;
const ON_THE_PANE: Point = Point::new(500.0, 120.0);

pub(crate) fn nonce() -> Nonce {
    Nonce::new([0x5e; 16])
}

fn mark(before: &str, after: &str) -> String {
    let so_far = format!("133;{before};flux={};{after}", nonce().as_text());
    format!("\x1b]{so_far}{}\x1b\\", so_far.len())
}

struct Ran {
    line: &'static str,
    printed: &'static [&'static str],
    // None is one that runs still.
    ended: Option<(u8, u32)>,
}

const STATUS: Ran = Ran {
    line: "git status -sb",
    printed: &[
        "## \x1b[32mmain\x1b[m...\x1b[31morigin/main\x1b[m [ahead 1]",
        " \x1b[31mM\x1b[m src/parser.rs",
        "\x1b[31m??\x1b[m notes.md",
    ],
    ended: Some((0, 38)),
};
const BUILD: Ran = Ran {
    line: "cargo build",
    printed: &[
        "\x1b[1;32m   Compiling\x1b[m orbit v0.3.1 (/Users/someone/src/orbit)",
        "\x1b[1;32m    Finished\x1b[m `dev` profile [unoptimized + debuginfo] target(s) in 4.21s",
    ],
    ended: Some((0, 4_310)),
};
const TEST: Ran = Ran {
    line: "cargo test parser",
    printed: &[
        "running 3 tests",
        "test parser::empty_line ... \x1b[32mok\x1b[m",
        "test parser::two_words ... \x1b[32mok\x1b[m",
        "test parser::a_quote_left_open ... \x1b[31mFAILED\x1b[m",
        "",
        "test result: \x1b[31mFAILED\x1b[m. 2 passed; 1 failed; finished in 0.02s",
    ],
    ended: Some((101, 860)),
};
const SERVES: Ran = Ran {
    line: "cargo run -- serve --port 8080",
    printed: &[
        "\x1b[1;32m     Running\x1b[m `target/debug/orbit serve --port 8080`",
        "listening on http://127.0.0.1:8080",
        "GET /        200  1.2ms",
        "GET /orbits  200  8.7ms",
        "GET /moon    404  0.4ms",
    ],
    ended: None,
};
const LIST: Ran = Ran {
    line: "ls",
    printed: &[
        "body.rs     frame.rs    lib.rs",
        "clock.rs    kepler.rs   main.rs",
    ],
    ended: Some((0, 6)),
};
const LOG: Ran = Ran {
    line: "git log --oneline -3",
    printed: &[
        "\x1b[33m4f0c2d1\x1b[m fix: a quote left open",
        "\x1b[33m9ab37e0\x1b[m feat: orbits by name",
        "\x1b[33m1d5528c\x1b[m test: two bodies",
    ],
    ended: Some((0, 21)),
};

const PROJECT: &str = "/Users/someone/src/orbit";
const DEEP: &str = "/Users/someone/src/orbit/crates/orbit-simulation/src/integrators/symplectic/fourth-order/tests/regression";

fn prompt() -> String {
    [mark("A", ""), mark("B", "")].concat()
}

// What a shell wrote from one prompt up to the next, and the branch the
// prompt was drawn on.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub(crate) written: String,
    pub(crate) branch: &'static str,
}

const MAIN: &str = "main";
const FIX: &str = "fix/quotes";
const LONG: &str = "feature/orbits-that-cross-are-found-before-they-are-drawn-and-not-after";

// What a shell in this folder wrote as these ran, each on its branch, and
// its prompt after the last where that has ended.
fn session(folder: &str, commands: &[(&Ran, &'static str)]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = commands
        .iter()
        .map(|(ran, branch)| Piece {
            written: written_by(ran),
            branch,
        })
        .collect();
    if let Some((_, branch)) = commands.last().filter(|(last, _)| last.ended.is_some()) {
        pieces.push(Piece {
            written: prompt(),
            branch,
        });
    }
    if let Some(first) = pieces.first_mut() {
        first
            .written
            .insert_str(0, &mark("F", &format!("folder={folder};")));
    }
    pieces
}

fn written_by(ran: &Ran) -> String {
    let mut written = [&prompt(), ran.line, "\r\n", &mark("C", "")].concat();
    for row in ran.printed {
        written += &[row, "\r\n"].concat();
    }
    if let Some((code, ms)) = ran.ended {
        written += &mark(&format!("D;{code}"), &format!("ms={ms};"));
    }
    written
}

fn all_on<const N: usize>(
    branch: &'static str,
    ran: [&'static Ran; N],
) -> Vec<(&'static Ran, &'static str)> {
    ran.map(|ran| (ran, branch)).to_vec()
}

// What each pane's shell wrote, in the order the panes are opened.
pub(crate) fn sessions(scene: &str) -> Vec<Vec<Piece>> {
    match scene {
        RUNNING => vec![session(PROJECT, &[(&BUILD, FIX), (&SERVES, LONG)])],
        SCROLLED => vec![session(
            PROJECT,
            &[
                all_on(MAIN, [&STATUS, &BUILD, &LOG, &TEST, &LIST, &STATUS]),
                all_on(FIX, [&BUILD, &TEST, &LOG, &LIST, &TEST]),
            ]
            .concat(),
        )],
        PANES => vec![
            session(PROJECT, &[(&LOG, MAIN), (&TEST, FIX)]),
            session(DEEP, &[(&LIST, MAIN), (&STATUS, LONG)]),
        ],
        _ => vec![session(
            PROJECT,
            &[(&STATUS, MAIN), (&BUILD, FIX), (&TEST, LONG)],
        )],
    }
}

// The scrolled one stops with the second command's header half off the
// pane's top: the first's header, its line and its output are above.
pub(crate) fn steps(scene: &str, cell_height: f32) -> Vec<Step> {
    let above = f32::from(u8::try_from(STATUS.printed.len() + 1).unwrap_or(u8::MAX));
    let wheel = |y| Step::Give(Input::Wheel(Wheel::Distance { x: 0.0, y }));
    match scene {
        SCROLLED => vec![
            Step::Give(Input::PointerMoved(ON_THE_PANE)),
            wheel(100_000.0),
            wheel(-(HEADER_HEIGHT + above * cell_height + HEADER_HEIGHT / 2.0)),
        ],
        PANES => vec![Step::Run(Action::SplitRight)],
        _ => vec![],
    }
}
