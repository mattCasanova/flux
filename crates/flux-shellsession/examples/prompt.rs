// A shell's screen as text, with no window: `/bin/sh` is started in
// a folder made for the run, with a made-up home and a fixed
// prompt and none of the person's own files, typed one command,
// and its screen printed once the command has run.
//
//   cargo run -p flux-shellsession --example prompt
//
// It needs a PTY, which Claude Code's sandbox does not give.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use flux_color::Color;
use flux_math::{GridSize, PaneHeights, PixelSize, TerminalSize};
use flux_palette::Palette;
use flux_paneframe::PaneFrame;
use flux_shell::{Known, launch};
use flux_shellsession::{COLORTERM, ShellSession, TERM, TERM_PROGRAM, TERM_PROGRAM_VERSION};
use flux_terminal::TerminalSetup;

const SH: &str = "/bin/sh";
const PROMPT: &str = "flux$";
const TYPED: &str = "echo hello\n";
const EXIT: &str = "exit\n";
const SIZE: GridSize = GridSize {
    columns: 40,
    rows: 6,
};
// No screen draws this shell, so its cell is made up: Menlo's at 14
// points on a plain screen.
const CELL: PixelSize = PixelSize {
    width: 8,
    height: 17,
};
// No theme is read here, so the colors a program would be told are
// made up too: white on black.
const PALETTE: Palette = Palette::new(Color::WHITE, Color::BLACK);
const DEADLINE: Duration = Duration::from_secs(10);

fn main() -> ExitCode {
    let folder = folder();
    let outcome = show(&folder);
    if let Err(error) = fs::remove_dir_all(&folder) {
        say(&format!("{} is left behind: {error}", folder.display()));
    }
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&error);
            ExitCode::FAILURE
        }
    }
}

// Under the build's own folder, so the run leaves nothing elsewhere.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp")
        .join(format!("flux-prompt-example-{}", std::process::id()))
}

const SHELL_SIZE: TerminalSize = TerminalSize {
    grid: SIZE,
    cell_pixels: CELL,
    heights: PaneHeights::NONE,
};

fn show(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| format!("no folder for the shell: {error}"))?;
    let mut launch = launch(Known {
        program: Path::new(SH),
        login: false,
        folder: Some(folder),
        term: TERM,
        colorterm: COLORTERM,
        term_program: TERM_PROGRAM,
        term_program_version: TERM_PROGRAM_VERSION,
        marks: None,
    })
    .map_err(|error| error.to_string())?;
    launch.set.extend([
        (OsString::from("HOME"), folder.into()),
        (OsString::from("PS1"), OsString::from(format!("{PROMPT} "))),
        // Else the shell writes what was typed to a file in its
        // home as it ends.
        (OsString::from("HISTFILE"), OsString::from("/dev/null")),
    ]);
    launch
        .unset
        .extend(["ENV", "BASH_ENV", "PROMPT_COMMAND"].map(OsString::from));

    let (wake, wakes) = channel();
    let mut session = ShellSession::start(
        &launch,
        SHELL_SIZE,
        TerminalSetup::new(PALETTE),
        move || {
            // The run may end with the shell still writing.
            let _ended = wake.send(());
        },
    )
    .map_err(|error| chain(&error))?;

    let start = Instant::now();
    let mut frame = None;
    let mut step = Step::Started;
    loop {
        let latest = session.latest();
        frame = latest.frame.or(frame);
        let rows = frame.as_ref().map_or_default(text);
        let at_the_prompt = rows.iter().rfind(|row| !row.is_empty()) == Some(&PROMPT.to_owned());
        step = match step {
            Step::Started if at_the_prompt => {
                let _sent = session.send(TYPED.as_bytes().to_vec());
                Step::Typed
            }
            Step::Typed if at_the_prompt && rows.iter().any(|row| row == "hello") => {
                print(&rows);
                // Ended before its folder is removed from under it.
                let _sent = session.send(EXIT.as_bytes().to_vec());
                Step::Leaving
            }
            Step::Leaving if latest.ended => return Ok(()),
            Step::Started | Step::Typed | Step::Leaving => step,
        };
        match wakes.recv_timeout(DEADLINE.saturating_sub(start.elapsed())) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                print(&rows);
                return Err(format!("the shell came no further than {step:?}"));
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Started,
    Typed,
    Leaving,
}

fn text(frame: &PaneFrame) -> Vec<String> {
    frame
        .rows()
        .iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect()
}

fn chain(error: &dyn std::error::Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        said.push_str(": ");
        said.push_str(&next.to_string());
        cause = next.source();
    }
    said
}

#[expect(
    clippy::print_stdout,
    reason = "the example's whole purpose is to print a shell's screen"
)]
fn print(rows: &[String]) {
    println!("+{}+", "-".repeat(usize::from(SIZE.columns)));
    for row in rows {
        println!("|{row:<width$}|", width = usize::from(SIZE.columns));
    }
    println!("+{}+", "-".repeat(usize::from(SIZE.columns)));
}

#[expect(
    clippy::print_stderr,
    reason = "an example run by hand says what went wrong where it was run"
)]
fn say(problem: &str) {
    eprintln!("{problem}");
}
