use std::time::Duration;

use flux_engine::News;
use flux_history::Entry;
use flux_input::{Button, Input, Modifiers, NamedKey, Press, Wheel};
use flux_keys::Action;
use flux_lookup::Found;
use flux_marks::Nonce;
use flux_math::Point;
use flux_paneframe::Changed;
use flux_testscene::{named, typed};

use crate::{Step, TODAY};

// Panes with a command's header above each prompt: made-up sessions, as
// a shell with Flux's marks writes them. Each scene is there twice, with
// the default settings' lines and with lines three times the text's size
// apart.
pub(crate) const HEADER: &str = "header";
pub(crate) const RUNNING: &str = "header-running";
pub(crate) const SCROLLED: &str = "header-scrolled";
pub(crate) const PANES: &str = "header-panes";
pub(crate) const TALL: &str = "-tall";
// What the box at a pane's foot has in it: a line half typed, nothing, a line
// under way, a loop of four lines half typed, a command over three rows, and
// more lines than it shows, with the caret among them; and two, one with the
// keyboard.
pub(crate) const BOX: &str = "box";
const BOX_EMPTY: &str = "box-empty";
// The same, with the strip's buttons in gray.
pub(crate) const BOX_MUTED: &str = "box-muted";
pub(crate) const BOX_RUNNING: &str = "box-running";
const BOX_LINES: &str = "box-lines";
const BOX_WRAPPED: &str = "box-wrapped";
const BOX_MOST: &str = "box-most";
pub(crate) const BOX_PANES: &str = "box-panes";
// The names the shells of these scenes can run.
const NAMES: &str = "names=git cargo ls mv for in do done;";
// A line of each color, and one that a command run before goes on from.
const BOX_COLORS: &str = "box-colors";
const BOX_OFFER: &str = "box-offer";
const COLORED: &str = "git log --oneline -- 'a file' $HOME | gerp \"$(ls -l)\" > out # why";
const HALF_TYPED: &str = "git commit -m \"fix: a qu";
const LONG_LINE: &str = "cargo run --release -- simulate --bodies 9 --from 2026-12-24 --to 2036-12-24 --step 60s --integrator fourth-order --output /tmp/orbits.csv --quiet --threads 8 --checkpoint /tmp/orbits.bin --checkpoint-every 30d --only mercury,venus,earth --label \"the inner three\"";
const LOOP: &str = "for body in mercury venus earth; do\n  cargo run --release -- simulate --only $body\n  mv orbits.csv $body.csv\ndone | te";
// How many lines the box of the most has, and how far up in them the caret is.
const MOST_LINES: usize = 24;
const UP_FROM_THE_LAST: usize = 15;
const DOWN_AGAIN: usize = 4;
// A selection dragged over two lines of the output.
const SELECTED: &str = "selected";
// The commands run before over the box, walked back through and searched, with
// some of other days.
const BOX_HISTORY: &str = "box-history";
const BOX_SEARCH: &str = "box-search";
const BEFORE: [(&str, u64); 8] = [
    ("git clone https://example.com/orbit.git", 400),
    ("cargo add nalgebra --no-default-features", 45),
    ("for f in *.csv; do\n  gzip \"$f\"\ndone", 20),
    (
        "git push --force-with-lease origin quotes-and-escapes-in-orbit-files",
        9,
    ),
    ("cargo clippy --workspace --all-targets", 3),
    ("cargo test --release", 2),
    ("git switch main", 1),
    ("git pull --rebase", 1),
];
const A_DAY: u64 = 86_400;
// A block's button, shown by the pointer over the block; its menu, let down
// from that button; and the menu where a right press on the block was.
const POINTED_AT: &str = "header-pointed-at";
const MENU: &str = "header-menu";
const RIGHT_PRESSED: &str = "header-right-press";
// The second block from the foot picked out, by the key pressed twice.
const PICKED: &str = "header-picked";
// In the rows of the second command, on the button of its header, and in
// the rows of the third.
const ON_A_BLOCK: Point = Point::new(700.0, 530.0);
const ON_ITS_BUTTON: Point = Point::new(1178.0, 504.0);
const ON_THE_NEXT_BLOCK: Point = Point::new(600.0, 620.0);
pub(crate) const SCENES: [&str; 21] = [
    PICKED,
    POINTED_AT,
    MENU,
    RIGHT_PRESSED,
    BOX_HISTORY,
    BOX_SEARCH,
    BOX_COLORS,
    BOX_OFFER,
    HEADER,
    RUNNING,
    SCROLLED,
    PANES,
    BOX,
    BOX_EMPTY,
    BOX_MUTED,
    BOX_RUNNING,
    BOX_LINES,
    BOX_WRAPPED,
    BOX_MOST,
    BOX_PANES,
    SELECTED,
];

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

pub(crate) struct Ran {
    pub(crate) line: &'static str,
    pub(crate) printed: &'static [&'static str],
    // None is one that runs still.
    pub(crate) ended: Option<(u8, u32)>,
}

pub(crate) const STATUS: Ran = Ran {
    line: "git status -sb",
    printed: &[
        "## \x1b[32mmain\x1b[m...\x1b[31morigin/main\x1b[m [ahead 1]",
        " \x1b[31mM\x1b[m src/parser.rs",
        "\x1b[31m??\x1b[m notes.md",
    ],
    ended: Some((0, 38)),
};
pub(crate) const BUILD: Ran = Ran {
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
pub(crate) const LIST: Ran = Ran {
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

pub(crate) const PROJECT: &str = "/Users/someone/src/orbit";
// What the strip at the window's foot says is changed there.
const CHANGED: Changed = Changed {
    files: 3,
    added: 58,
    removed: 9,
    and_more: false,
};
// What git said was changed as each command in a repository began, in
// turn: a header says its own.
const CHANGED_THEN: [Option<Changed>; 4] = [
    Some(Changed {
        files: 2,
        added: 14,
        removed: 3,
        and_more: false,
    }),
    Some(CHANGED),
    None,
    Some(Changed {
        files: 12,
        added: 240,
        removed: 96,
        and_more: false,
    }),
];
const DEEP: &str = "/Users/someone/src/orbit/crates/orbit-simulation/src/integrators/symplectic/fourth-order/tests/regression";

fn prompt() -> String {
    [mark("A", ""), mark("B", "")].concat()
}

// What a shell wrote from one prompt up to the next, and the branch the
// prompt was drawn on.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub(crate) written: String,
    // None in no repository.
    pub(crate) branch: Option<&'static str>,
    // As git said while the prompt waited.
    pub(crate) changes: Option<Changed>,
}

// Where a piece's first prompt ends, in its bytes: all of it where it has
// none.
pub(crate) fn prompt_ends(written: &str) -> usize {
    let prompt = prompt();
    let starts = written.find(&prompt);
    starts.map_or(written.len(), |starts| starts + prompt.len())
}

// What ran and the branch its prompt was drawn on.
type On = (&'static Ran, Option<&'static str>);

// What one pane's shell wrote, and what it did once its tab was behind.
#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub(crate) pieces: Vec<Piece>,
    pub(crate) behind: Vec<Piece>,
    // Whether its program reads keys as they are pressed, as an editor or
    // an agent does: one that has gone quiet then waits for the person.
    pub(crate) reads_keys: bool,
}

pub(crate) const MAIN: &str = "main";
pub(crate) const FIX: &str = "fix/quotes";
pub(crate) const LONG: &str =
    "feature/orbits-that-cross-are-found-before-they-are-drawn-and-not-after";

// What a shell in this folder wrote as these ran, each on its branch, and
// its prompt after the last where that has ended.
pub(crate) fn session(folder: &str, commands: &[On]) -> Session {
    let mut pieces = wrote(commands);
    if let Some(first) = pieces.first_mut() {
        first.written.insert_str(
            0,
            &[mark("F", &format!("folder={folder};")), mark("N", NAMES)].concat(),
        );
    }
    Session {
        pieces,
        behind: Vec::new(),
        reads_keys: false,
    }
}

pub(crate) fn wrote(commands: &[On]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = commands
        .iter()
        .zip(CHANGED_THEN.into_iter().cycle())
        .map(|((ran, branch), changes)| Piece {
            written: written_by(ran),
            branch: *branch,
            changes: branch.and(changes),
        })
        .collect();
    if let Some((_, branch)) = commands.last().filter(|(last, _)| last.ended.is_some()) {
        pieces.push(Piece {
            written: prompt(),
            branch: *branch,
            changes: None,
        });
    }
    pieces
}

fn written_by(ran: &Ran) -> String {
    let line = ran.line.replace(' ', "%20");
    let starts = mark("C", &format!("line={line};"));
    let mut written = [&prompt(), ran.line, "\r\n", &starts].concat();
    for row in ran.printed {
        written += &[row, "\r\n"].concat();
    }
    if let Some((code, ms)) = ran.ended {
        written += &mark(&format!("D;{code}"), &format!("ms={ms};"));
    }
    written
}

fn all_on<const N: usize>(branch: &'static str, ran: [&'static Ran; N]) -> Vec<On> {
    ran.map(|ran| (ran, Some(branch))).to_vec()
}

// What each pane's shell wrote, in the order the panes are opened.
pub(crate) fn sessions(scene: &str) -> Vec<Session> {
    match scene {
        RUNNING => vec![session(
            PROJECT,
            &[(&BUILD, Some(FIX)), (&SERVES, Some(LONG))],
        )],
        SCROLLED => vec![session(
            PROJECT,
            &[
                all_on(MAIN, [&STATUS, &BUILD, &LOG, &TEST, &LIST, &STATUS]),
                all_on(FIX, [&BUILD, &TEST, &LOG, &LIST, &TEST]),
            ]
            .concat(),
        )],
        BOX_EMPTY | BOX_MUTED => {
            let opened = Piece {
                written: [&mark("F", &format!("folder={PROJECT};")), &*prompt()].concat(),
                branch: Some(MAIN),
                changes: None,
            };
            vec![Session {
                pieces: vec![opened],
                behind: Vec::new(),
                reads_keys: false,
            }]
        }
        BOX | BOX_COLORS | BOX_OFFER | BOX_HISTORY | BOX_SEARCH | SELECTED | BOX_LINES
        | BOX_WRAPPED | BOX_MOST => {
            vec![session(
                PROJECT,
                &all_on(MAIN, [&STATUS, &BUILD, &LIST, &TEST, &LOG]),
            )]
        }
        BOX_RUNNING => vec![session(
            PROJECT,
            &[(&STATUS, Some(FIX)), (&SERVES, Some(FIX))],
        )],
        PANES | BOX_PANES => vec![
            session(PROJECT, &[(&LOG, Some(MAIN)), (&TEST, Some(FIX))]),
            session(DEEP, &[(&LIST, Some(MAIN)), (&STATUS, Some(LONG))]),
        ],
        _ => vec![session(
            PROJECT,
            &[
                (&STATUS, Some(MAIN)),
                (&BUILD, Some(FIX)),
                (&TEST, Some(LONG)),
            ],
        )],
    }
}

fn ran_before() -> Step {
    let entries = BEFORE.iter().filter_map(|(command, days)| {
        let at = TODAY.saturating_sub(days * A_DAY);
        Entry::of(command.as_bytes().to_vec(), Some(at))
    });
    Step::Tell(News::History(Found::Before(entries.collect())))
}

// The pointer comes over a block, and presses its button or the block.
fn to_a_block(scene: &str) -> Option<Vec<Step>> {
    let pressed = |button| {
        Step::Give(Input::Button {
            button,
            press: Press::Pressed,
        })
    };
    let moved = |to| Step::Give(Input::PointerMoved(to));
    match scene {
        POINTED_AT => Some(vec![moved(ON_A_BLOCK)]),
        MENU => Some(vec![moved(ON_ITS_BUTTON), pressed(Button::Left)]),
        RIGHT_PRESSED => Some(vec![moved(ON_THE_NEXT_BLOCK), pressed(Button::Right)]),
        PICKED => Some(vec![
            Step::Run(Action::PrevBlock),
            Step::Run(Action::PrevBlock),
        ]),
        _ => None,
    }
}

// The scrolled one stops with the second command's header half off the
// pane's top: the first's header, its line and its output are above.
pub(crate) fn steps(scene: &str, cell_height: f32) -> Vec<Step> {
    let above = f32::from(u8::try_from(STATUS.printed.len() + 1).unwrap_or(u8::MAX));
    let wheel = |y| Step::Give(Input::Wheel(Wheel::Distance { x: 0.0, y }));
    if let Some(steps) = to_a_block(scene) {
        return steps;
    }
    match scene {
        SCROLLED => vec![
            Step::Give(Input::PointerMoved(ON_THE_PANE)),
            wheel(100_000.0),
            wheel(-(HEADER_HEIGHT + above * cell_height + HEADER_HEIGHT / 2.0)),
        ],
        PANES | BOX_PANES => vec![Step::Run(Action::SplitRight)],
        BOX => keys_of(HALF_TYPED),
        BOX_EMPTY | BOX_MUTED => vec![Step::Count(CHANGED)],
        SELECTED => vec![
            Step::Give(Input::PointerMoved(Point::new(400.0, 560.0))),
            Step::Give(Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            }),
            Step::Give(Input::PointerMoved(Point::new(500.0, 700.0))),
        ],
        BOX_HISTORY => {
            let ups = [NamedKey::ArrowUp; 4].map(|up| Step::Give(Input::Key(named(up))));
            std::iter::once(ran_before()).chain(ups).collect()
        }
        BOX_SEARCH => {
            let held = |control| {
                Step::Give(Input::Modifiers(Modifiers {
                    control,
                    ..Modifiers::default()
                }))
            };
            let ctrl_r = [held(true), Step::Give(Input::Key(typed("r"))), held(false)];
            let begins = std::iter::once(ran_before()).chain(ctrl_r);
            begins.chain(keys_of("o git")).collect()
        }
        BOX_COLORS => keys_of(COLORED),
        BOX_OFFER => keys_of("git s"),
        BOX_LINES => keys_of(LOOP),
        BOX_WRAPPED => keys_of(LONG_LINE),
        BOX_MOST => {
            let lines: Vec<String> = (1..=MOST_LINES)
                .map(|line| format!("mv orbit-{line}.csv \"$archive/2026-12-{line:02}.csv\""))
                .collect();
            let go = |key, times| {
                std::iter::repeat_with(move || Step::Give(Input::Key(named(key)))).take(times)
            };
            let mut steps = keys_of(&lines.join("\n"));
            steps.extend(go(NamedKey::ArrowUp, UP_FROM_THE_LAST));
            steps.extend(go(NamedKey::ArrowDown, DOWN_AGAIN));
            steps
        }
        _ => vec![],
    }
}

// As a person types it: Shift+Enter between two lines.
fn keys_of(text: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    for character in text.chars() {
        if character == '\n' {
            let shift = |shift| {
                Step::Give(Input::Modifiers(Modifiers {
                    shift,
                    ..Modifiers::default()
                }))
            };
            let enter = Step::Give(Input::Key(named(NamedKey::Enter)));
            steps.extend([shift(true), enter, shift(false)]);
        } else {
            let key = typed(&character.to_string());
            steps.push(Step::Give(Input::Key(key)));
        }
    }
    steps
}
